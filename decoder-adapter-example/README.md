# Decoder adapter integration point

This folder intentionally does not contain a fake JT decoder. Integrate a licensed/validated decoder here and expose `window.NexusJTDecoder.decode(arrayBuffer)` as documented in `docs/ARCHITECTURE-0.4.md`.

Required output today:

```js
[
  {
    positions: new Float32Array([x0, y0, z0, x1, y1, z1, x2, y2, z2]),
    indices: new Uint16Array([0, 1, 2])
  }
]
```

Coordinates must be finite and triangles must use the same coordinate convention. Assembly transforms and part IDs are not yet consumed by this renderer version.
