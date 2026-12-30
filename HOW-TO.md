# Nexus 0.5.2 — setup and test

## Browser extension
1. Edit `extension/manifest.json` and replace the example host in `host_permissions` and `content_scripts.matches` with your authorized Easy Plan URL.
2. Open `edge://extensions` or `chrome://extensions`.
3. Enable Developer mode and choose **Load unpacked**.
4. Select the `extension` folder, then reload the application tab.
5. Keep the Siemens Default Viewer enabled; Nexus does not take it over.

The MAIN-world transfer observer runs at `document_start`. It observes the application's own matching transfer responses; it does not create/replay signed requests.

## Optional desktop host
Prerequisites: Rust, the platform WebView dependency and the wasm32 target.
The desktop build currently also requires the recorded `core/crates/nexus-engine/src/viewer.js`,
which has not yet been reconstructed.

```powershell
rustup target add wasm32-unknown-unknown
cargo build --manifest-path core/crates/nexus-app/Cargo.toml --release
```

Run with a URL:

```powershell
nexus-engine.exe http://your-authorized-server:3000/
```

Or place the URL on the first line of `site.txt` beside the executable. If neither is supplied, the source screenshot's example default address is used.

## Tests
Run `.\run.ps1` on Windows, or run:

```sh
node --test tests/*.test.cjs
cd core && cargo test --workspace
```

Rust tests were authored but not run in this environment because Rust is unavailable.

## JT status
The built-in reader validates the JT header, TOC and segment bounds. It does not yet decode LSG, Shape LOD, compressed mesh streams, PMI or real CAD surfaces. A successful header parse is not proof of full model rendering. Use real, authorized JT fixtures when available.
