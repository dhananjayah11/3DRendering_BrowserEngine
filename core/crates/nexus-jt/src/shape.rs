//! Shape LOD segments: dual-mesh topology, vertex records and triangles.

use crate::packet::{hash16, hash32, hash32_each, lag1, packet};
use crate::reader::{fail, need, Guid, Reader, Res};
use crate::scene::{POLYGON_LOD, TRI_STRIP_LOD};

const MAX_CORNERS: usize = 1 << 27;

/// Triangles ready for upload: three floats per vertex, three indices per triangle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    pub positions: Vec<f32>,
    /// Empty when the file stores no normals.
    pub normals: Vec<f32>,
    pub indices: Vec<u32>,
}

struct Topology {
    degrees: Vec<Vec<i32>>, valences: Vec<i32>, flags: Vec<i32>, masks: Vec<Vec<i32>>, high: Vec<Vec<i32>>,
    large: Vec<i32>, split_faces: Vec<i32>, split_slots: Vec<i32>, mask_bits: u32,
}

fn read_topology(r: &mut Reader, major: u32) -> Res<Topology> {
    let eight = |r: &mut Reader| (0..8).map(|_| packet(r, major)).collect::<Res<Vec<_>>>();
    let degrees = eight(r)?;
    let valences = packet(r, major)?;
    let groups = packet(r, major)?;
    let flags = lag1(packet(r, major)?);
    let masks = eight(r)?;
    let mut high = vec![packet(r, major)?];
    if major < 10 { high.push(packet(r, major)?); }
    let n = r.count(4)?;
    let large = (0..n).map(|_| r.i32()).collect::<Res<Vec<_>>>()?;
    let split_faces = lag1(packet(r, major)?);
    let split_slots = packet(r, major)?;
    let stored = r.u32()?;
    let mut h = degrees.iter().chain([&valences, &groups]).fold(0, |h, a| hash32(a, h));
    h = hash16(&flags, h);
    h = masks.iter().chain(&high).chain([&large, &split_faces, &split_slots]).fold(h, |h, a| hash32(a, h));
    need(h == stored, "Topology hash mismatch")?;
    Ok(Topology { degrees, valences, flags, masks, high, large, split_faces, split_slots, mask_bits: if major < 10 { 30 } else { 32 } })
}

/// Which corners of a vertex begin a new attribute record.
enum Mask { Small(u64), Large { start: usize, words: usize } }

impl Mask {
    /// Number of set bits among the first `bits` corners.
    fn rank(&self, large: &[i32], bits: usize) -> usize {
        match *self {
            Mask::Small(m) => (if bits >= 64 { m } else { m & ((1 << bits) - 1) }).count_ones() as usize,
            Mask::Large { start, words } => {
                let w = &large[start..start + words];
                let full = bits / 32;
                let whole: u32 = w[..full].iter().map(|x| x.count_ones()).sum();
                let part = if bits % 32 == 0 { 0 } else { (w[full] as u32 & ((1 << (bits % 32)) - 1)).count_ones() };
                (whole + part) as usize
            }
        }
    }
}

const NONE: i32 = -1;
const INCONSISTENT: &str = "Inconsistent topology";

struct Face { degree: usize, start: usize, empty: usize, mask: Mask, attr_start: usize, attr_count: usize, removed: bool }
struct Vertex { valence: usize, start: usize }

/// The file stores the dual mesh: dual vertices are polygons, dual faces are vertices.
struct Dual<'a> {
    t: &'a Topology,
    verts: Vec<Vertex>, vert_faces: Vec<i32>,
    faces: Vec<Face>, face_verts: Vec<i32>,
    degree_pos: [usize; 8], mask_pos: [usize; 8], large_pos: usize, split_pos: usize,
    attrs: usize, active: Vec<usize>,
}

fn inc(i: usize, n: usize) -> usize { if i + 1 >= n { 0 } else { i + 1 } }
fn dec(i: usize, n: usize) -> usize { if i > 0 { i - 1 } else { n - 1 } }

impl<'a> Dual<'a> {
    fn face_ring(&self, f: usize) -> &[i32] { let x = &self.faces[f]; &self.face_verts[x.start..x.start + x.degree] }
    fn vert_ring(&self, v: usize) -> &[i32] { let x = &self.verts[v]; &self.vert_faces[x.start..x.start + x.valence] }
    fn vert_slot(&self, f: usize, v: i32) -> Option<usize> { self.face_ring(f).iter().position(|&x| x == v) }
    fn face_slot(&self, v: usize, f: usize) -> Res<usize> {
        match self.vert_ring(v).iter().position(|&x| x == f as i32) { Some(i) => Ok(i), None => fail(INCONSISTENT) }
    }

    fn new_vertex(&mut self) -> Res<Option<usize>> {
        let v = self.verts.len();
        let Some(&n) = self.t.valences.get(v) else { return Ok(None) };
        need(n > 0 && n < 65536, "Bad vertex valence")?;
        let start = self.vert_faces.len();
        need(start + n as usize <= MAX_CORNERS, "Shape is too large")?;
        self.verts.push(Vertex { valence: n as usize, start });
        self.vert_faces.resize(start + n as usize, NONE);
        Ok(Some(v))
    }

    fn set_face_vertex(&mut self, f: usize, slot: usize, v: usize) {
        let face = &mut self.faces[f];
        let at = &mut self.face_verts[face.start + slot];
        if *at == NONE { face.empty -= 1; }
        *at = v as i32;
    }

    /// Place `v` on face `f` and copy the faces it shares with its two neighbours there.
    fn add_vertex(&mut self, v: usize, face_slot: usize, f: usize, vert_slot: usize) -> Res<()> {
        self.set_face_vertex(f, vert_slot, v);
        let (start, degree) = (self.faces[f].start, self.faces[f].degree);
        let (own, valence) = (self.verts[v].start, self.verts[v].valence);
        let before = self.face_verts[start + dec(vert_slot, degree)];
        let after = self.face_verts[start + inc(vert_slot, degree)];
        if before != NONE {
            let o = own + inc(face_slot, valence);
            if self.vert_faces[o] == NONE {
                let k = self.face_slot(before as usize, f)?;
                let ring = self.vert_ring(before as usize);
                self.vert_faces[o] = ring[dec(k, ring.len())];
            }
        }
        if after != NONE {
            let o = own + dec(face_slot, valence);
            if self.vert_faces[o] == NONE {
                let k = self.face_slot(after as usize, f)?;
                let ring = self.vert_ring(after as usize);
                self.vert_faces[o] = ring[inc(k, ring.len())];
            }
        }
        Ok(())
    }

    fn context(&self, v: usize) -> usize {
        let n = self.verts[v].valence;
        let (base, regular) = match n { 3 => (0, 6), 4 => (3, 4), 5 => return 6, _ => return 7 };
        let (mut known, mut sum) = (0, 0);
        for &f in self.vert_ring(v) { if f != NONE { known += 1; sum += self.faces[f as usize].degree; } }
        base + match sum.cmp(&(known * regular)) { std::cmp::Ordering::Less => 0, std::cmp::Ordering::Equal => 1, _ => 2 }
    }

    fn activate_face(&mut self, v: usize, slot: usize) -> Res<()> {
        let c = self.context(v);
        let Some(&d) = self.t.degrees[c].get(self.degree_pos[c]) else { return fail("Face degrees are exhausted") };
        self.degree_pos[c] += 1;
        let at = self.verts[v].start + slot;
        if d == 0 {
            let (back, position) = (self.t.split_faces.get(self.split_pos), self.t.split_slots.get(self.split_pos));
            self.split_pos += 1;
            let back = back.copied().unwrap_or(0);
            need(back > 0 && back as usize <= self.active.len(), "Bad split face offset")?;
            let f = self.active[self.active.len() - back as usize];
            let position = position.copied().unwrap_or(-1);
            need(position >= 0 && (position as usize) < self.faces[f].degree, "Bad split position")?;
            self.vert_faces[at] = f as i32;
            return self.add_vertex(v, slot, f, position as usize);
        }
        need(d > 0 && d < 65536, "Bad face degree")?;
        let degree = d as usize;
        let mask = if degree <= 64 {
            let k = degree.saturating_sub(2).min(7);
            let q = self.mask_pos[k];
            self.mask_pos[k] += 1;
            let word = |a: &[i32]| a.get(q).map(|&x| u64::from(x as u32));
            let Some(mut m) = word(&self.t.masks[k]) else { return fail("Attribute masks are exhausted") };
            if k == 7 {
                m &= (1 << self.t.mask_bits) - 1;
                for (i, h) in self.t.high.iter().enumerate() { m |= word(h).unwrap_or(0) << (self.t.mask_bits * (i as u32 + 1)); }
            }
            Mask::Small(if degree < 64 { m & ((1 << degree) - 1) } else { m })
        } else {
            let (start, words) = (self.large_pos, degree.div_ceil(32));
            self.large_pos += words;
            need(self.large_pos <= self.t.large.len(), "Attribute masks are exhausted")?;
            Mask::Large { start, words }
        };
        let f = self.faces.len();
        let start = self.face_verts.len();
        need(start + degree <= MAX_CORNERS, "Shape is too large")?;
        self.face_verts.resize(start + degree, NONE);
        let attr_count = mask.rank(&self.t.large, degree);
        self.faces.push(Face { degree, start, empty: degree, mask, attr_start: self.attrs, attr_count, removed: false });
        self.attrs += attr_count;
        self.vert_faces[at] = f as i32;
        self.set_face_vertex(f, 0, v);
        self.active.push(f);
        Ok(())
    }

    /// Walk both ways from the first face, joining faces already known, then open the rest.
    fn complete_vertex(&mut self, v: usize, slot: usize) -> Res<()> {
        let (n, start) = (self.verts[v].valence, self.verts[v].start);
        let (mut f, mut j, mut i) = (self.vert_faces[start] as usize, slot, 1);
        while i < n && self.vert_faces[start + i] != NONE {
            let g = self.vert_faces[start + i] as usize;
            j = dec(j, self.faces[f].degree);
            let w = self.face_ring(f)[j];
            if w == NONE { break; }
            let Some(k) = self.vert_slot(g, w) else { return fail(INCONSISTENT) };
            let k = dec(k, self.faces[g].degree);
            self.add_vertex(v, i, g, k)?;
            (f, j) = (g, k);
            i += 1;
        }
        if i >= n { return Ok(()); }
        let first = i;
        (f, j, i) = (self.vert_faces[start] as usize, slot, n - 1);
        while self.vert_faces[start + i] != NONE {
            let g = self.vert_faces[start + i] as usize;
            j = inc(j, self.faces[f].degree);
            let w = self.face_ring(f)[j];
            if w == NONE { break; }
            let Some(k) = self.vert_slot(g, w) else { return fail(INCONSISTENT) };
            let k = inc(k, self.faces[g].degree);
            self.add_vertex(v, i, g, k)?;
            (f, j) = (g, k);
            i -= 1;
            if i < first { return Ok(()); }
        }
        for q in first..=i { self.activate_face(v, q)?; }
        Ok(())
    }

    /// The nearly finished face among the 16 most recent ones.
    fn next_active(&mut self) -> Option<usize> {
        while self.active.last().is_some_and(|&f| self.faces[f].removed) { self.active.pop(); }
        let (mut best, mut face) = (usize::MAX, None);
        let mut i = self.active.len();
        while i > 0 && i > self.active.len().saturating_sub(16) {
            i -= 1;
            let f = self.active[i];
            if self.faces[f].removed { self.active.remove(i); continue; }
            if self.faces[f].empty < best { best = self.faces[f].empty; face = Some(f); }
        }
        face
    }

    fn decode(t: &'a Topology) -> Res<Self> {
        let mut d = Dual { t, verts: Vec::with_capacity(t.valences.len()), vert_faces: Vec::new(), faces: Vec::new(), face_verts: Vec::new(),
            degree_pos: [0; 8], mask_pos: [0; 8], large_pos: 0, split_pos: 0, attrs: 0, active: Vec::new() };
        while let Some(v) = d.new_vertex()? {
            for i in 0..d.verts[v].valence { d.activate_face(v, i)?; }
            while let Some(f) = d.next_active() {
                // Slots are only ever filled, so the search never has to restart.
                let mut slot = 0;
                while slot < d.faces[f].degree {
                    if d.face_ring(f)[slot] != NONE { slot += 1; continue; }
                    let Some(w) = d.new_vertex()? else { return fail("Vertex valences are exhausted") };
                    let at = d.verts[w].start;
                    d.vert_faces[at] = f as i32;
                    d.add_vertex(w, 0, f, slot)?;
                    d.complete_vertex(w, slot)?;
                }
                d.faces[f].removed = true;
            }
        }
        need(t.degrees.iter().zip(d.degree_pos).all(|(a, n)| a.len() == n) && d.split_pos == t.split_faces.len(), "Topology symbols were not fully consumed")?;
        Ok(d)
    }
}

/// Writers hash unquantised components either as whole arrays or word by word.
fn check_hash(r: &mut Reader, arrays: &[Vec<i32>], message: &'static str) -> Res<()> {
    let stored = r.u32()?;
    need(arrays.iter().fold(0, |h, a| hash32(a, h)) == stored || arrays.iter().fold(0, |h, a| hash32_each(a, h)) == stored, message)
}

/// Full-precision components: JT 10 stores IEEE bits, JT 9 splits sign/exponent and mantissa.
fn float_bits(r: &mut Reader, major: u32, predict: fn(Vec<i32>) -> Vec<i32>) -> Res<Vec<i32>> {
    let mut high = predict(packet(r, major)?);
    if major >= 10 { return Ok(high); }
    let low = predict(packet(r, major)?);
    need(low.len() == high.len(), "Bad mantissa count")?;
    for (h, l) in high.iter_mut().zip(low) { *h = (*h << 23) | (l & 0x7f_ffff); }
    Ok(high)
}
fn as_floats(codes: Vec<i32>) -> Vec<f32> { codes.into_iter().map(|c| f32::from_bits(c as u32)).collect() }

fn read_coordinates(r: &mut Reader, major: u32, count: usize) -> Res<Vec<Vec<f32>>> {
    let (n, parts) = (r.i32()?, r.u8()?);
    need(parts == 3 && n >= 0, "Unsupported coordinate layout")?;
    let mut ranges = [(0f64, 0f64, 0u8); 3];
    for q in &mut ranges { *q = (r.f32()?.into(), r.f32()?.into(), r.u8()?); }
    let mut codes = Vec::with_capacity(3);
    for q in &ranges {
        let c = if q.2 > 0 { lag1(packet(r, major)?) } else { float_bits(r, major, lag1)? };
        need(c.len() == n as usize && c.len() == count, "Bad coordinate count")?;
        codes.push(c);
    }
    check_hash(r, &codes, "Coordinate hash mismatch")?;
    Ok(codes.into_iter().zip(ranges).map(|(c, (min, max, bits))| {
        if bits == 0 { return as_floats(c); }
        let steps = 2f64.powi(bits.into()) - 1.0;
        c.into_iter().map(|v| (min + (f64::from(v as u32) - 0.5) * (max - min) / steps) as f32).collect()
    }).collect())
}

fn deering(codes: impl ExactSizeIterator<Item = i64>, bits: u32) -> Vec<f32> {
    const PSI_MAX: f64 = 0.615479709;
    let steps = 1i64 << bits;
    let theta = |t: i64| (PSI_MAX * t as f64 / steps as f64).tan().asin().sin_cos();
    let psi = |p: i64| (PSI_MAX * p as f64 / steps as f64).sin_cos();
    // Angles repeat, so large shapes look them up instead of recomputing five trig calls per normal.
    let table = codes.len() as i64 > steps;
    let thetas: Vec<_> = if table { (-1..=steps).map(theta).collect() } else { Vec::new() };
    let psis: Vec<_> = if table { (0..steps).map(psi).collect() } else { Vec::new() };
    let mut out = Vec::with_capacity(codes.len() * 3);
    for c in codes {
        let (sextant, octant) = (c >> (2 * bits + 3) & 7, c >> (2 * bits) & 7);
        let (t, p) = (steps - (c >> bits & (steps - 1)) - (sextant & 1), c & (steps - 1));
        let (sin_t, cos_t) = if table { thetas[(t + 1) as usize] } else { theta(t) };
        let (sin_p, cos_p) = if table { psis[p as usize] } else { psi(p) };
        let (a, b, d) = (cos_t * cos_p, sin_p, sin_t * cos_p);
        let n = match sextant { 1 => [d, b, a], 2 => [b, d, a], 3 => [b, a, d], 4 => [d, a, b], 5 => [a, d, b], _ => [a, b, d] };
        for (k, x) in n.into_iter().enumerate() { out.push(if octant & (4 >> k) != 0 { x } else { -x } as f32); }
    }
    out
}

fn read_normals(r: &mut Reader, major: u32, count: usize) -> Res<Vec<f32>> {
    let (n, parts, bits) = (r.i32()?, r.u8()?, u32::from(r.u8()?));
    need(parts == 3 && bits <= 13, "Unsupported normal layout")?;
    need(n >= 0 && n as usize == count, "Bad normal count")?;
    let packets = |r: &mut Reader, k: usize, read: fn(&mut Reader, u32) -> Res<Vec<i32>>| -> Res<Vec<Vec<i32>>> {
        let all = (0..k).map(|_| read(r, major)).collect::<Res<Vec<_>>>()?;
        need(all.iter().all(|a| a.len() == count), "Bad normal count")?;
        check_hash(r, &all, "Normal hash mismatch")?;
        Ok(all)
    };
    if bits > 0 && major >= 10 {
        let codes = packets(r, 1, packet)?;
        return Ok(deering(codes[0].iter().map(|&c| i64::from(c as u32)), bits));
    }
    if bits > 0 {
        // JT 9 stores sextant, octant, theta and psi separately.
        let q = packets(r, 4, packet)?;
        let step = 1i64 << bits;
        return Ok(deering((0..count).map(|i| ((i64::from(q[0][i]) * 8 + i64::from(q[1][i])) * step + i64::from(q[2][i])) * step + i64::from(q[3][i])), bits));
    }
    let axes = packets(r, 3, |r, major| float_bits(r, major, |a| a))?;
    Ok((0..count).flat_map(|i| [axes[0][i], axes[1][i], axes[2][i]]).map(|c| f32::from_bits(c as u32)).collect())
}

/// Decode one shape segment body. `None` means the segment holds no supported, non-empty mesh.
pub(crate) fn decode_shape(bytes: &[u8], start: usize, major: u32) -> Res<Option<Mesh>> {
    let mut r = Reader::new(bytes, start);
    let length = r.i32()?;
    need(length > 21 && length as usize <= r.left(), "Bad shape element length")?;
    let mut r = Reader::new(&bytes[..r.p + length as usize], r.p);
    let kind: Guid = r.guid()?;
    if kind != TRI_STRIP_LOD && kind != POLYGON_LOD { return Ok(None); }
    r.skip(5)?;
    if major < 10 { r.skip(4 + 8 + 2 + 4 + 2)?; } else { r.skip(2 + 8 + 4 + 16 + 1 + 4 + 1 + 4 + 1)?; }
    let t = read_topology(&mut r, major)?;
    let dual = Dual::decode(&t)?;
    let bindings = r.u32()?;
    r.skip(8)?;
    let (faces, records) = (r.i32()?, r.i32()?);
    if faces <= 0 { return Ok(None); }
    need(faces as usize == dual.faces.len() && records >= 0 && records as usize == dual.attrs, "Topology and vertex counts disagree")?;
    need(bindings & 14 != 0, "Shape has no coordinates")?;
    let axes = read_coordinates(&mut r, major, dual.faces.len())?;
    let normals = if bindings & 24 != 0 { Some(read_normals(&mut r, major, dual.attrs)?) } else { None };
    build_mesh(&dual, &axes, normals).map(|m| (!m.indices.is_empty()).then_some(m))
}

fn build_mesh(dual: &Dual, axes: &[Vec<f32>], normals: Option<Vec<f32>>) -> Res<Mesh> {
    let by_attr = normals.is_some();
    let mut positions = Vec::with_capacity(3 * if by_attr { dual.attrs } else { dual.faces.len() });
    for (f, face) in dual.faces.iter().enumerate() {
        let p = [axes[0][f], axes[1][f], axes[2][f]];
        for _ in 0..if by_attr { face.attr_count } else { 1 } { positions.extend_from_slice(&p); }
    }
    let mut indices = Vec::with_capacity(dual.vert_faces.len() * 2);
    let mut ring = Vec::new();
    for v in 0..dual.verts.len() {
        if dual.t.flags.get(v).is_some_and(|&x| x != 0) { continue; }
        ring.clear();
        for &f in dual.vert_ring(v) {
            need(f != NONE, INCONSISTENT)?;
            if !by_attr { ring.push(f as u32); continue; }
            let face = &dual.faces[f as usize];
            need(face.attr_count > 0, "Vertex has no attribute record")?;
            // Corners before the first marked one continue the last record around the vertex.
            let before = dual.vert_slot(f as usize, v as i32).map_or(0, |s| face.mask.rank(&dual.t.large, s + 1));
            ring.push((face.attr_start + if before == 0 { face.attr_count - 1 } else { before - 1 }) as u32);
        }
        for i in 2..ring.len() { indices.extend([ring[0], ring[i - 1], ring[i]]); }
    }
    Ok(Mesh { positions, normals: normals.unwrap_or_default(), indices })
}
