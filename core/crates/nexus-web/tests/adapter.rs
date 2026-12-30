use nexus_web::{nexus_alloc, nexus_decode, nexus_map_call, nexus_map_read, nexus_out_clear, nexus_out_len, nexus_out_ptr};
use serde_json::{json, Value};

fn input(bytes: &[u8]) -> *mut u8 {
    let ptr = nexus_alloc(bytes.len());
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()); }
    ptr
}

fn output() -> Vec<u8> {
    unsafe { std::slice::from_raw_parts(nexus_out_ptr(), nexus_out_len()) }.to_vec()
}

#[test]
fn invalid_jt_returns_an_aligned_error_header() {
    let bytes = b"not a JT file";
    unsafe { nexus_decode(input(bytes), bytes.len()); }
    let out = output();
    let len = u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
    let header: Value = serde_json::from_slice(&out[4..4 + len]).unwrap();
    assert!(header["error"].as_str().is_some());
    assert_eq!(out.len() % 4, 0);
    nexus_out_clear();
    assert_eq!(nexus_out_len(), 0);
}

#[test]
fn map_calls_use_json_and_report_bad_requests() {
    let body = br#"{"ServiceData":{"modelObjects":{"line":{"props":{"bl_line_name":{"uiValues":["Part"]}}}}}}"#;
    assert!(unsafe { nexus_map_read(input(body), body.len()) });
    let request = br#"["names"]"#;
    unsafe { nexus_map_call(input(request), request.len()); }
    assert_eq!(serde_json::from_slice::<Value>(&output()).unwrap(), json!([["line", "Part"]]));

    let invalid = br#"["setVisible", [], "yes"]"#;
    unsafe { nexus_map_call(input(invalid), invalid.len()); }
    assert!(serde_json::from_slice::<Value>(&output()).unwrap()["error"].is_string());
}

#[test]
fn invalid_response_encoding_is_reported() {
    let bytes = [0xff];
    assert!(!unsafe { nexus_map_read(input(&bytes), bytes.len()) });
    assert!(serde_json::from_slice::<Value>(&output()).unwrap()["error"].is_string());
}
