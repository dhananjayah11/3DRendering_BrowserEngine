# JT pipeline status

## Implemented in this update
- Binary-safe multipart/byteranges parser.
- Parsing of per-part headers and Content-Range metadata.
- Decoder adapter contract.
- Basic mesh payload validation.
- Synthetic multipart parser test.

## Not implemented yet
- Live Siemens response capture/integration.
- JT segment interpretation or JT decoding.
- Geometry/assembly transform extraction.
- GPU upload of decoded meshes.
- Multi-part scene graph and production renderer integration.

## Why a real decoder is still required
The multipart response is a transport envelope. Its parts are byte ranges, not necessarily independently decodable JT files. A decoder must understand the exact JT version, segment layout, compression, and any Siemens-specific transfer conventions. Do not concatenate or reinterpret payload bytes as vertex arrays.

## Safe next capture
In DevTools Network, select `multijtsmultisegments/` and record:
- Response `Content-Type` including the boundary parameter.
- Response `Content-Length`, if present.
- Per-part `Content-Type` and `Content-Range` headers, if DevTools exposes them.

Redact cookies, authorization, file tickets, signed URLs, and binary model data. Do not share production credentials or protected model payloads.
