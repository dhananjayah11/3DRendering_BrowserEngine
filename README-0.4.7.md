# Nexus 0.4.7 — authorised Siemens JT transfer response capture

This increment observes the multipart response to Siemens' own `multijtsmultisegments` request. It does not manufacture, replay, persist, or expose tickets, cookies, or authentication headers.

## What is implemented
- A MAIN-world bridge observes Siemens-originated `fetch` and `XMLHttpRequest` responses for `multijtsmultisegments`.
- Only multipart response bodies are forwarded to the isolated Nexus content script.
- Nexus parses the multipart body with the existing binary-safe parser and records each part's `Content-Range` when present.
- In the extension execution context, `window.__NEXUS__.jtTransferDiagnostics()` reports captured byte/part counts and ranges.
- `window.__NEXUS__.exportCapturedJtTransferResponse()` downloads the raw multipart response as `nexus-siemens-jt-transfer.multipart`.

## Test procedure
1. Load the unpacked `extension` directory in Chrome/Edge on the Siemens workstation.
2. Open the configured Siemens URL and load/expand a component normally in Siemens.
3. In DevTools, choose the **Nexus Viewer Integration Extension** execution context.
4. Run `window.__NEXUS__.jtTransferDiagnostics()`.
5. If it returns capture details, run `window.__NEXUS__.exportCapturedJtTransferResponse()` to save the exact raw multipart response.

## Important current limitation
This captures the authorised JT transfer response, not a standalone `.jt` file. The screenshot shows `tickets`, `segments`, and `guids`, and a multipart response; it does not establish that the returned selected segment set is the complete JT file. The next implementation step is to map the response parts to the requested segment identities, reconstruct/validate the JT container, and then decode LSG + Shape LOD. No JT geometry decoder is claimed in this release.

The host match is set to `http://10.22.134.58:3000/*` based on the supplied screenshots. Change the match in `manifest.json` if the Siemens deployment URL differs.
