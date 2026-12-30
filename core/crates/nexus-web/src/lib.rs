//! Browser entry points. JavaScript copies input into memory from [`nexus_alloc`], calls one of
//! the functions, which takes ownership of that input, and reads the result at
//! [`nexus_out_ptr`]/[`nexus_out_len`] before the next call.

use std::cell::RefCell;

use nexus_network::NetworkMap;
use serde_json::{json, Value};

thread_local! {
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static MAP: RefCell<NetworkMap> = RefCell::default();
}

#[no_mangle]
pub extern "C" fn nexus_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// # Safety
/// `ptr` and `len` must come from one `nexus_alloc(len)` call and not be used again.
unsafe fn take(ptr: *mut u8, len: usize) -> Box<[u8]> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) }
}

#[no_mangle]
pub extern "C" fn nexus_out_ptr() -> *const u8 { OUT.with_borrow(|o| o.as_ptr()) }
#[no_mangle]
pub extern "C" fn nexus_out_len() -> usize { OUT.with_borrow(Vec::len) }
/// Releases the last result, which for a large model is worth many megabytes.
#[no_mangle]
pub extern "C" fn nexus_out_clear() { OUT.set(Vec::new()); }

/// # Safety
/// `ptr` and `len` must come from one `nexus_alloc(len)` call and not be used again.
#[no_mangle]
pub unsafe extern "C" fn nexus_decode(ptr: *mut u8, len: usize) { let input = unsafe { take(ptr, len) }; OUT.set(decode(&input)); }

/// Learns from a response body; the result is `true` when the map changed.
/// # Safety
/// `ptr` and `len` must come from one `nexus_alloc(len)` call and not be used again.
#[no_mangle]
pub unsafe extern "C" fn nexus_map_read(ptr: *mut u8, len: usize) -> bool {
    let input = unsafe { take(ptr, len) };
    match std::str::from_utf8(&input) {
        Ok(body) => MAP.with_borrow_mut(|m| m.read(body)),
        Err(error) => {
            OUT.set(json!({ "error": error.to_string() }).to_string().into_bytes());
            false
        }
    }
}

/// Runs an `[operation, argument, ...]` request on the map and leaves JSON as the result.
///
/// # Safety
/// `ptr` and `len` must come from one `nexus_alloc(len)` call and not be used again.
#[no_mangle]
pub unsafe extern "C" fn nexus_map_call(ptr: *mut u8, len: usize) {
    let input = unsafe { take(ptr, len) };
    let result = match serde_json::from_slice(&input) {
        Ok(request) => MAP.with_borrow_mut(|m| call(m, &request)),
        Err(error) => json!({ "error": error.to_string() }),
    };
    OUT.set(result.to_string().into_bytes());
}

fn call(map: &mut NetworkMap, request: &Value) -> Value {
    let uids = || request[1].as_array().and_then(|a| {
        a.iter().map(|u| u.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>()
    });
    match request[0].as_str() {
        Some("names") => json!(map.names()),
        Some("filesUnder") => match uids() {
            Some(ids) => json!(map.files_under(&ids)),
            None => json!({ "error": "filesUnder requires an array of line IDs" }),
        },
        Some("linesOf") => match request[1].as_str() {
            Some(text) => json!(map.lines_of(text)),
            None => json!({ "error": "linesOf requires a file key" }),
        },
        Some("setVisible") => match (uids(), request[2].as_bool()) {
            (Some(ids), Some(visible)) => json!(map.set_visible(&ids, visible)),
            _ => json!({ "error": "setVisible requires an array of line IDs and a boolean" }),
        },
        Some("hiddenFiles") => json!(map.hidden_files()),
        Some("markShapeless") => match request[1].as_str() {
            Some(text) => { map.mark_shapeless(text); Value::Null }
            None => json!({ "error": "markShapeless requires a file key" }),
        },
        Some("showAll") => { map.show_all(); Value::Null }
        _ => json!({ "error": "unknown map operation" }),
    }
}

/// Result: length of the JSON header, the header, zero padding to 4 bytes, then all numbers.
/// Offsets in the header count 4-byte words from the start of the numbers.
fn decode(bytes: &[u8]) -> Vec<u8> {
    // WebAssembly runs this on one core; several files are decoded side by side by the caller.
    let model = match nexus_jt::decode_with_threads(bytes, 1) {
        Ok(model) => model,
        Err(error) => return pack(&json!({ "error": error.to_string() }), 0),
    };
    pack_model(&model)
}

fn pack_model(model: &nexus_jt::Model) -> Vec<u8> {
    let mut at = 0;
    let mut place = |len: usize| { let start = at; at += len; [start, len] };
    let meshes: Vec<Value> = model.meshes.iter().map(|m| json!({
        "positions": place(m.positions.len()), "normals": place(m.normals.len()), "indices": place(m.indices.len())
    })).collect();
    let drawable: Vec<bool> = model.meshes.iter().map(|m| {
        let vertices = m.positions.len() / 3;
        vertices >= 3 && m.positions.len() % 3 == 0 && !m.indices.is_empty() && m.indices.len() % 3 == 0
            && (m.normals.is_empty() || m.normals.len() == m.positions.len())
            && m.positions.iter().chain(&m.normals).all(|v| v.is_finite())
            && m.indices.iter().all(|&i| (i as usize) < vertices)
    }).collect();
    let mut failed = model.failed_shapes;
    let parts: Vec<Value> = model.parts.iter().filter_map(|p| {
        let ok = drawable.get(p.mesh as usize).copied().unwrap_or(false);
        if !ok { failed = failed.saturating_add(1); return None; }
        let (min, max) = bounds(&model.meshes[p.mesh as usize].positions, &p.transform);
        Some(json!({ "id": p.id, "name": p.name, "color": p.color, "mesh": p.mesh,
            "transform": p.transform, "min": min, "max": max }))
    }).collect();
    let header = json!({ "version": model.version, "warnings": model.warnings,
        "failedShapes": failed, "meshes": meshes, "parts": parts });
    let mut out = pack(&header, at * 4);
    for m in &model.meshes {
        for v in m.positions.iter().chain(&m.normals) { out.extend(v.to_le_bytes()); }
        for v in &m.indices { out.extend(v.to_le_bytes()); }
    }
    out
}

fn pack(header: &Value, extra: usize) -> Vec<u8> {
    let text = header.to_string();
    let mut out = Vec::with_capacity(8 + text.len() + extra);
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
    out.resize(out.len().next_multiple_of(4), 0);
    out
}

fn bounds(positions: &[f32], m: &[f32; 16]) -> ([f32; 3], [f32; 3]) {
    let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for p in positions.chunks_exact(3) {
        for k in 0..3 {
            let v = m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2] + m[12 + k];
            min[k] = min[k].min(v);
            max[k] = max[k].max(v);
        }
    }
    (min, max)
}

#[cfg(test)]
#[path = "../tests/support/packing.rs"]
mod tests;
