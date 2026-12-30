//! Compiles the engine to WebAssembly and packs it, with its page script, into one text.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    data.chunks(3).flat_map(|c| {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        (0..4).map(move |i| if i <= c.len() { char::from(SET[((n >> (18 - 6*i)) & 63) as usize]) } else { '=' })
    }).collect()
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_owned();
    for name in ["nexus-engine", "nexus-jt", "nexus-knowledge", "nexus-network"] { println!("cargo:rerun-if-changed={}", crates.join(name).display()); }
    println!("cargo:rerun-if-changed=build.rs");

    let status = Command::new(env::var_os("CARGO").unwrap())
        .args(["build", "--release", "--target", "wasm32-unknown-unknown", "-p", "nexus-engine", "--target-dir"]).arg(out.join("wasm"))
        .current_dir(crates.parent().unwrap())
        // Options for this computer's programs do not apply to WebAssembly.
        .env_remove("RUSTFLAGS").env_remove("CARGO_ENCODED_RUSTFLAGS")
        .status().expect("cargo runs");
    assert!(status.success(), "the engine does not compile; is the wasm32-unknown-unknown target installed?");

    let bound = out.join("bound");
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(out.join("wasm/wasm32-unknown-unknown/release/nexus_engine.wasm"))
        .no_modules(true).unwrap().typescript(false).generate(&bound).expect("bindings");
    let glue = fs::read_to_string(bound.join("nexus_engine.js")).unwrap();
    let wasm = base64(&fs::read(bound.join("nexus_engine_bg.wasm")).unwrap());
    let page = fs::read_to_string(crates.join("nexus-engine/src/page.js")).unwrap();
    let text = serde_json::to_string(&glue).unwrap();
    // "__SITE__" is filled in when the program starts. Other sites and frames stop at the first line.
    fs::write(out.join("engine.js"), format!(
        "(() => {{\nif (window.top !== window || location.origin !== \"__SITE__\") return;\n{glue}\nconst GLUE = {text};\nconst WASM = \"{wasm}\";\n{page}\n}})();\n")).unwrap();

    // One page that opens JT files from disk; it needs no server.
    let viewer = fs::read_to_string(crates.join("nexus-engine/src/viewer.js")).unwrap();
    fs::write(out.join("viewer.html"), format!(
        "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Nexus JT viewer</title>\n\
<style>body{{margin:0;height:100vh;display:flex;flex-direction:column;font:13px sans-serif}}header{{display:flex;gap:10px;align-items:center;padding:6px 10px;border-bottom:1px solid #ccd}}canvas{{flex:1;min-height:0;width:100%;touch-action:none}}</style>\n\
<header><input type=\"file\" id=\"file\" accept=\".jt\"><button id=\"edges\">Edges</button><span id=\"status\">Choose a JT file or drop it here.</span></header>\n\
<canvas></canvas>\n<script>\n{glue}\nconst WASM = \"{wasm}\";\n{viewer}</script>\n")).unwrap();
}
