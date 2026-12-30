//! Saved-mesh format: little-endian, checksummed, tied to the decoder version that produced it.

use std::sync::Arc;

use nexus_jt::{Annotation, Mesh, Model, Part, DECODER_VERSION};

const MAGIC: &[u8; 8] = b"NEXUSMSH";
const FORMAT: u32 = 2;
const HEADER: usize = 32;

/// 128-bit content fingerprint. Fast and collision-safe against accidents, not against a deliberate attacker.
pub fn fingerprint(bytes: &[u8]) -> u128 {
    const P: [u64; 4] = [0x9e37_79b9_7f4a_7c15, 0xbf58_476d_1ce4_e5b9, 0x94d0_49bb_1331_11eb, 0xd6e8_feb8_6659_fd93];
    let mut lanes = P;
    let word = |s: &[u8]| { let mut a = [0; 8]; a[..s.len()].copy_from_slice(s); u64::from_le_bytes(a) };
    let mut step = |block: &[u8]| {
        for (i, s) in block.chunks(8).enumerate() { lanes[i] = (lanes[i] ^ word(s)).wrapping_mul(P[i]).rotate_left(29); }
    };
    let blocks = bytes.chunks_exact(32);
    let rest = blocks.remainder();
    blocks.for_each(&mut step);
    step(rest);
    let mix = |mut x: u64| { x ^= x >> 30; x = x.wrapping_mul(P[1]); x ^= x >> 27; x = x.wrapping_mul(P[2]); x ^ x >> 31 };
    let fold = |seed: u64| lanes.iter().fold(mix(seed ^ bytes.len() as u64), |h, &l| mix(h.wrapping_mul(P[0]) ^ l));
    u128::from(fold(1)) << 64 | u128::from(fold(2))
}

pub fn encode(m: &Model) -> Vec<u8> {
    let floats: usize = m.meshes.iter().map(|x| x.positions.len() + x.normals.len() + x.indices.len()).sum();
    let mut w = Vec::with_capacity(HEADER + floats * 4 + m.parts.len() * 160);
    w.extend(MAGIC);
    w.extend(FORMAT.to_le_bytes());
    w.extend(DECODER_VERSION.to_le_bytes());
    w.resize(HEADER, 0);
    fn int(w: &mut Vec<u8>, x: usize) { w.extend((x as u32).to_le_bytes()); }
    fn text(w: &mut Vec<u8>, s: &str) { int(w, s.len()); w.extend(s.as_bytes()); }
    text(&mut w, &m.version);
    int(&mut w, m.failed_shapes as usize);
    int(&mut w, m.warnings.len());
    for s in &m.warnings { text(&mut w, s); }
    int(&mut w, m.unread_segments.len());
    for (&kind, &n) in &m.unread_segments { int(&mut w, kind.into()); int(&mut w, n as usize); }
    int(&mut w, m.meshes.len());
    for x in &m.meshes {
        for n in [x.positions.len(), x.normals.len(), x.indices.len()] { int(&mut w, n); }
        for v in x.positions.iter().chain(&x.normals) { w.extend(v.to_le_bytes()); }
        for v in &x.indices { w.extend(v.to_le_bytes()); }
    }
    int(&mut w, m.parts.len());
    for p in &m.parts {
        text(&mut w, &p.id);
        int(&mut w, usize::from(p.name.is_some()) | usize::from(p.color.is_some()) << 1);
        if let Some(s) = &p.name { text(&mut w, s); }
        for v in p.color.iter().flatten().chain(&p.transform) { w.extend(v.to_le_bytes()); }
        int(&mut w, p.mesh as usize);
    }
    int(&mut w, m.annotations.len());
    for a in &m.annotations {
        text(&mut w, &a.id);
        text(&mut w, &a.name);
        for list in [&a.lines, &a.triangles, &a.frame] { int(&mut w, list.len()); for v in list { w.extend(v.to_le_bytes()); } }
    }
    let sum = fingerprint(&w[HEADER..]);
    w[16..32].copy_from_slice(&sum.to_le_bytes());
    w
}

struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() { return None; }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn words<T>(&mut self, n: usize, f: fn([u8; 4]) -> T) -> Option<Vec<T>> {
        Some(self.take(n.checked_mul(4)?)?.chunks_exact(4).map(|c| f([c[0], c[1], c[2], c[3]])).collect())
    }
    fn int(&mut self) -> Option<usize> { Some(self.words(1, u32::from_le_bytes)?[0] as usize) }
    fn floats<const N: usize>(&mut self) -> Option<[f32; N]> { self.words(N, f32::from_le_bytes)?.try_into().ok() }
    fn text(&mut self) -> Option<String> { let n = self.int()?; String::from_utf8(self.take(n)?.to_vec()).ok() }
}

/// `None` when the copy is damaged or was made by another decoder version.
pub fn decode(bytes: &[u8]) -> Option<Model> {
    let (head, body) = (bytes.get(..HEADER)?, &bytes[HEADER..]);
    let current = &head[..8] == MAGIC && head[8..12] == FORMAT.to_le_bytes() && head[12..16] == DECODER_VERSION.to_le_bytes();
    if !current || head[16..32] != fingerprint(body).to_le_bytes() { return None; }
    let mut r = Cursor(body);
    let mut m = Model { version: r.text()?, failed_shapes: r.int()? as u32, ..Model::default() };
    for _ in 0..r.int()? { m.warnings.push(r.text()?); }
    for _ in 0..r.int()? { m.unread_segments.insert(r.int()? as u8, r.int()? as u32); }
    for _ in 0..r.int()? {
        let (p, n, i) = (r.int()?, r.int()?, r.int()?);
        m.meshes.push(Arc::new(Mesh { positions: r.words(p, f32::from_le_bytes)?, normals: r.words(n, f32::from_le_bytes)?, indices: r.words(i, u32::from_le_bytes)? }));
    }
    for _ in 0..r.int()? {
        let id = r.text()?;
        let has = r.int()?;
        let name = if has & 1 != 0 { Some(r.text()?) } else { None };
        let color = if has & 2 != 0 { Some(r.floats()?) } else { None };
        m.parts.push(Part { id, name, color, transform: r.floats()?, mesh: r.int()? as u32 });
    }
    for _ in 0..r.int()? {
        let (id, name) = (r.text()?, r.text()?);
        let mut list = || { let n = r.int()?; r.words(n, f32::from_le_bytes) };
        m.annotations.push(Annotation { id, name, lines: list()?, triangles: list()?, frame: list()? });
    }
    (r.0.is_empty() && m.parts.iter().all(|p| (p.mesh as usize) < m.meshes.len())).then_some(m)
}
