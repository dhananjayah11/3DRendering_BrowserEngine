# Windows deployment

1. On Mac, edit `extension/manifest.json` and replace `REPLACE-WITH-SIEMENS-HOST` in both `host_permissions` and `content_scripts.matches` with the real HTTPS host.
2. Test locally in Chrome if the Mac can access that host. Otherwise package the folder and transfer it to Windows.
3. Zip the `extension` folder. On Windows, extract it to a stable folder.
4. Open `chrome://extensions`, enable Developer mode, click Load unpacked, and select the extracted `extension` folder (the folder containing `manifest.json`).
5. Open Easy Plan and inspect DevTools Console. Run `window.__NEXUS__.diagnostics()` and `window.__NEXUS__.startTestScene()`.
6. This is parallel test mode. Siemens renderer remains untouched. No JT decoding or renderer takeover is implemented.
