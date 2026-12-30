# Nexus tests

Run all Node tests:

```sh
node --test tests/*.test.cjs
```

Coverage includes acquisition/discovery, decoder adapter contracts, multipart parsing, scene/selection, mesh rendering smoke behavior, page observer safety, and engine lifecycle.

Rust tests:

```sh
cd core
cargo test --workspace
```

The optional desktop host is a separate workspace:

```sh
cargo test --manifest-path core/crates/nexus-app/Cargo.toml
```

Its build requires the WebAssembly target and matching wasm-bindgen CLI; see `HOW-TO.md`.

The screenshot/video recordings show several JT fixtures (`c211.jt`, `pmi_sample.jt`, `sample.jt`, `RsevolXscbolt.jt`, `Scbolt.jt`), but the binary fixture bytes were not included in the uploaded project archives. They are not fabricated here.
