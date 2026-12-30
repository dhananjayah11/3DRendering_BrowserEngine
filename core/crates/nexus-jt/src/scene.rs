//! Logical scene graph and whole-file decoding.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::compress::{decode_xz, inflate_zlib};
use crate::pmi::{read_pmi, Annotation};
use crate::reader::{fail, need, DecodeError, Guid, Reader, Res};
use crate::shape::{decode_shape, Mesh};

const fn guid(a: u32, b: u16, c: u16, d: [u8; 8]) -> Guid {
    let (a, b, c) = (a.to_le_bytes(), b.to_le_bytes(), c.to_le_bytes());
    [a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]
}
const fn family(a: u32) -> Guid { guid(a, 0x2ac8, 0x11d1, [0x9b, 0x6b, 0x00, 0x80, 0xc7, 0xbb, 0x59, 0x97]) }

const END: Guid = [0xff; 16];
const PARTITION: Guid = family(0x10dd103e);
const GROUP: Guid = family(0x10dd101b);
const INSTANCE: Guid = family(0x10dd102a);
const LOD: Guid = family(0x10dd102c);
const RANGE_LOD: Guid = family(0x10dd104c);
const SWITCH: Guid = family(0x10dd10f3);
const PART: Guid = guid(0xce357244, 0x38fb, 0x11d1, [0xa5, 0x06, 0x00, 0x60, 0x97, 0xbd, 0xc6, 0xe1]);
const META: Guid = guid(0xce357245, 0x38fb, 0x11d1, [0xa5, 0x06, 0x00, 0x60, 0x97, 0xbd, 0xc6, 0xe1]);
const TRI_STRIP_NODE: Guid = family(0x10dd1077);
const POLYGON_NODE: Guid = family(0x10dd1048);
const MATERIAL: Guid = family(0x10dd1030);
const TRANSFORM: Guid = family(0x10dd1083);
const STRING: Guid = family(0x10dd106e);
const LATE_LOADED: Guid = guid(0xe0b05be5, 0xfbbd, 0x11d1, [0xa3, 0xa7, 0x00, 0xaa, 0x00, 0xd1, 0x09, 0x54]);
pub(crate) const TRI_STRIP_LOD: Guid = family(0x10dd10ab);
pub(crate) const POLYGON_LOD: Guid = family(0x10dd109f);

const GROUPS: [Guid; 7] = [PARTITION, GROUP, LOD, RANGE_LOD, SWITCH, PART, META];
const LSG_SEGMENT: u8 = 1;
const PMI_SEGMENT: u8 = 3;
const SHAPE_SEGMENTS: std::ops::RangeInclusive<i32> = 6..=16;
const MAX_WARNINGS: usize = 200;
const MAX_VISITS: usize = 5_000_000;
const IDENTITY: [f64; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

/// One placed shape. Repeated shapes point at the same mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Scene graph path such as `2/14/20`.
    pub id: String,
    pub name: Option<String>,
    pub color: Option<[f32; 4]>,
    /// Index into [`Model::meshes`].
    pub mesh: u32,
    /// Column-major part-to-file transform, into millimetres.
    pub transform: [f32; 16],
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    pub version: String,
    pub meshes: Vec<Arc<Mesh>>,
    pub parts: Vec<Part>,
    /// Dimensions, notes, tolerances and surface finishes.
    pub annotations: Vec<Annotation>,
    pub warnings: Vec<String>,
    pub failed_shapes: u32,
    /// Segment types present in the file but not read (B-Rep, wireframe, ...), with counts.
    pub unread_segments: BTreeMap<u8, u32>,
}

impl Model {
    pub fn triangles(&self) -> usize { self.parts.iter().map(|p| self.meshes[p.mesh as usize].indices.len() / 3).sum() }
}

struct Entry { offset: usize, length: usize, kind: u8 }
struct Container { major: u32, version: String, entries: Vec<Entry>, index: HashMap<Guid, usize> }

fn read_container(bytes: &[u8]) -> Res<Container> {
    need(bytes.len() > 109, "This is not a JT file")?;
    let version = bytes[..80].strip_prefix(b"Version ").and_then(|v| {
        let digits = |s: &[u8]| s.iter().take_while(|c| c.is_ascii_digit()).count();
        let a = digits(v);
        let b = digits(v.get(a + 1..)?);
        (a > 0 && a < 4 && b > 0 && v[a] == b'.').then(|| String::from_utf8_lossy(&v[..a + 1 + b]).into_owned())
    });
    let Some(version) = version else { return fail("This is not a JT file") };
    let major: u32 = version.split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0);
    if major != 9 && major != 10 { return fail(format!("JT {version} is not supported (9.x and 10.x are)")); }
    let mut r = Reader::new(bytes, 80);
    need(r.u8()? == 0, "Big-endian JT files are not supported")?;
    r.skip(4)?;
    let offset = |r: &mut Reader| if major >= 10 { r.u64() } else { r.u32().map(u64::from) };
    let toc = offset(&mut r)?;
    r.p = usize::try_from(toc).unwrap_or(usize::MAX);
    let n = r.count(28)?;
    let mut c = Container { major, version, entries: Vec::with_capacity(n), index: HashMap::with_capacity(n) };
    for _ in 0..n {
        let id = r.guid()?;
        let (start, length, kind) = (offset(&mut r)?, r.u32()?, (r.u32()? >> 24) as u8);
        if length < 24 || start.checked_add(length.into()).is_none_or(|end| end > bytes.len() as u64) { continue; }
        let entry = Entry { offset: start as usize, length: length as usize, kind };
        match c.index.get(&id) {
            Some(&i) => c.entries[i] = entry,
            None => { c.index.insert(id, c.entries.len()); c.entries.push(entry); }
        }
    }
    Ok(c)
}

fn expand<'a>(bytes: &'a [u8], entry: &Entry) -> Res<Cow<'a, [u8]>> {
    let body = &bytes[entry.offset + 24..entry.offset + entry.length];
    let mut r = Reader::new(body, 0);
    let flag = r.u32()?;
    if flag != 2 && flag != 3 { return Ok(body.into()); }
    let (n, codec) = (r.i32()?, r.u8()?);
    need(n > 0, "Bad compressed segment length")?;
    let data = &body[r.p..body.len().min(r.p + n as usize - 1)];
    match codec {
        1 => Ok(data.into()),
        2 => inflate_zlib(data).map(Cow::from),
        3 => decode_xz(data).map(Cow::from),
        _ => fail(format!("Unsupported JT segment compression {codec}")),
    }
}

struct Node { kind: Guid, ignore: bool, attrs: Vec<i32>, children: Vec<i32> }
enum Attribute { Transform([f64; 16]), Color([f32; 4]) }
enum Atom { Text(String), Segment(Guid, i32) }

#[derive(Default)]
struct Graph {
    root: Option<i32>,
    nodes: HashMap<i32, Node>,
    attrs: HashMap<i32, Attribute>,
    atoms: HashMap<i32, Atom>,
    props: HashMap<i32, Vec<(i32, i32)>>,
}

fn elements(r: &mut Reader, mut f: impl FnMut(Guid, i32, Reader) -> Res<()>) -> Res<()> {
    loop {
        let n = r.i32()?;
        need(n >= 16 && n as usize <= r.left(), "Bad scene graph element")?;
        let next = r.p + n as usize;
        let mut e = Reader::new(&r.b[..next], r.p);
        let kind = e.guid()?;
        if kind != END {
            e.skip(1)?;
            let id = e.i32()?;
            f(kind, id, e)?;
        }
        r.p = next;
        if kind == END { return Ok(()); }
    }
}

fn read_scene_graph(data: &[u8], major: u32) -> Res<Graph> {
    let mut r = Reader::new(data, 0);
    let w = if major < 10 { 2 } else { 1 };
    let mut g = Graph::default();
    let ids = |e: &mut Reader| -> Res<Vec<i32>> { let n = e.count(4)?; (0..n).map(|_| e.i32()).collect() };
    elements(&mut r, |kind, id, mut e| {
        if kind == TRANSFORM || kind == MATERIAL {
            e.skip(if major < 10 { 7 } else { 10 } + w)?;
            let stored = e.u16()?;
            if kind == TRANSFORM {
                let n = stored.count_ones() as usize;
                let wide = n > 0 && e.left() >= n * 8;
                let mut m = IDENTITY;
                for (k, x) in m.iter_mut().enumerate() {
                    if stored & (0x8000 >> k) != 0 { *x = if wide { e.f64()? } else { e.f32()?.into() }; }
                }
                g.attrs.insert(id, Attribute::Transform(m));
            } else {
                e.skip(16)?;
                let (red, green, blue, opacity) = (e.f32()?, e.f32()?, e.f32()?, e.f32()?);
                // Without the blending flag a material is solid, whatever its opacity says.
                g.attrs.insert(id, Attribute::Color([red, green, blue, if stored & 0x10 != 0 { opacity } else { 1.0 }]));
            }
            return Ok(());
        }
        let group = GROUPS.contains(&kind);
        if !group && ![INSTANCE, TRI_STRIP_NODE, POLYGON_NODE].contains(&kind) { return Ok(()); }
        e.skip(w)?;
        let ignore = e.u32()? & 1 != 0;
        let attrs = ids(&mut e)?;
        let mut children = Vec::new();
        if group { e.skip(w)?; children = ids(&mut e)?; }
        else if kind == INSTANCE { e.skip(w)?; children.push(e.i32()?); }
        g.nodes.insert(id, Node { kind, ignore, attrs, children });
        g.root.get_or_insert(id);
        Ok(())
    })?;
    elements(&mut r, |kind, id, mut e| {
        if kind != STRING && kind != LATE_LOADED { return Ok(()); }
        e.skip(w + 4 + w)?;
        let atom = if kind == STRING { Atom::Text(e.string()?) } else { Atom::Segment(e.guid()?, e.i32()?) };
        g.atoms.insert(id, atom);
        Ok(())
    })?;
    r.skip(2)?;
    for _ in 0..r.count(4)? {
        let id = r.i32()?;
        let mut list = Vec::new();
        loop {
            let key = r.i32()?;
            if key == 0 { break; }
            list.push((key, r.i32()?));
        }
        g.props.insert(id, list);
    }
    Ok(g)
}

impl Graph {
    fn name(&self, id: i32) -> Option<&str> {
        let is_name = |key: &i32| matches!(self.atoms.get(key), Some(Atom::Text(t)) if t == "JT_PROP_NAME");
        let (_, value) = self.props.get(&id)?.iter().find(|(key, _)| is_name(key))?;
        match self.atoms.get(value) { Some(Atom::Text(t)) if !t.is_empty() => Some(t), _ => None }
    }
    /// Millimetres in the unit of the node, where it names one.
    fn unit(&self, id: i32) -> Option<f64> {
        let text = |id: &i32| match self.atoms.get(id) { Some(Atom::Text(t)) => Some(t.as_str()), _ => None };
        let (_, value) = self.props.get(&id)?.iter().find(|(key, _)| text(key) == Some("JT_PROP_MEASUREMENT_UNITS"))?;
        Some(match text(value)?.to_ascii_lowercase().as_str() {
            "micrometers" => 0.001,
            "millimeters" => 1.0,
            "centimeters" => 10.0,
            "decimeters" => 100.0,
            "meters" => 1000.0,
            "kilometers" => 1_000_000.0,
            "mils" => 0.0254,
            "inches" => 25.4,
            "feet" => 304.8,
            "yards" => 914.4,
            "miles" => 1_609_344.0,
            _ => return None,
        })
    }
    fn shapes(&self, id: i32) -> impl Iterator<Item = Guid> + '_ {
        self.props.get(&id).into_iter().flatten().filter_map(|(_, value)| match self.atoms.get(value) {
            Some(Atom::Segment(segment, kind)) if SHAPE_SEGMENTS.contains(kind) => Some(*segment),
            _ => None,
        })
    }
}

fn multiply(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut o = [0.0; 16];
    for c in 0..4 { for r in 0..4 { for k in 0..4 { o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k]; } } }
    o
}

/// Everything a node inherits from the nodes above it.
#[derive(Clone, Copy)]
struct Inherited<'a> { world: [f64; 16], unit: Option<f64>, color: Option<[f32; 4]>, name: Option<&'a str> }

struct Walk<'a, S> { graph: &'a Graph, shape: S, parts: Vec<Part>, visits: usize, external: usize, unit: f64 }

impl<'a, S: FnMut(Guid) -> Option<u32>> Walk<'a, S> {
    fn visit(&mut self, id: i32, mut above: Inherited<'a>, path: &str, depth: u32) -> Res<bool> {
        let graph = self.graph;
        let Some(node) = graph.nodes.get(&id) else { return Ok(false) };
        if node.ignore || depth > 200 { return Ok(false); }
        self.visits += 1;
        need(self.visits <= MAX_VISITS, "JT scene graph is too large")?;
        for a in &node.attrs {
            match graph.attrs.get(a) {
                Some(Attribute::Transform(m)) => above.world = multiply(&above.world, m),
                Some(Attribute::Color(c)) => above.color = Some(*c),
                None => {}
            }
        }
        above.name = graph.name(id).or(above.name);
        if above.unit.is_none() { above.unit = graph.unit(id); }
        let path = if path.is_empty() { id.to_string() } else { format!("{path}/{id}") };
        if node.kind == TRI_STRIP_NODE || node.kind == POLYGON_NODE {
            let Some(mesh) = graph.shapes(id).find_map(&mut self.shape) else { return Ok(false) };
            let unit = above.unit.unwrap_or(1.0);
            if self.parts.is_empty() { self.unit = unit; }
            let mut transform = above.world.map(|x| x as f32);
            for (i, x) in above.world.iter().enumerate().filter(|(i, _)| i % 4 != 3) { transform[i] = (x * unit) as f32; }
            self.parts.push(Part { id: path, name: above.name.map(Into::into), color: above.color, mesh, transform });
            return Ok(true);
        }
        if node.kind == PARTITION && node.children.is_empty() && graph.root != Some(id) { self.external += 1; }
        let mut made = false;
        for &child in &node.children {
            made |= self.visit(child, above, &path, depth + 1)?;
            // Range-LOD children are alternatives, finest first.
            if made && node.kind == RANGE_LOD { break; }
        }
        Ok(made)
    }
    fn run(graph: &'a Graph, shape: S) -> Res<Self> {
        let mut w = Walk { graph, shape, parts: Vec::new(), visits: 0, external: 0, unit: 1.0 };
        if let Some(root) = graph.root { w.visit(root, Inherited { world: IDENTITY, unit: None, color: None, name: None }, "", 0)?; }
        Ok(w)
    }
}

type Decoded = Res<Option<Mesh>>;

fn decode_all(jobs: &[usize], threads: usize, decode: impl Fn(usize) -> Decoded + Sync) -> Vec<(usize, Decoded)> {
    let threads = threads.min(jobs.len());
    if threads <= 1 { return jobs.iter().map(|&j| (j, decode(j))).collect(); }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some(&j) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) { done.push((j, decode(j))); }
        done
    };
    std::thread::scope(|s| {
        let helpers: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
        let mut all = work();
        for h in helpers { all.extend(h.join().expect("shape decoder panicked")); }
        all
    })
}

/// Decode every visible triangle mesh, using all processor cores.
pub fn decode(bytes: &[u8]) -> Result<Model, DecodeError> {
    decode_with_threads(bytes, std::thread::available_parallelism().map_or(1, |n| n.get()))
}

/// As [`decode`], with a fixed number of threads. Results do not depend on `threads`.
pub fn decode_with_threads(bytes: &[u8], threads: usize) -> Result<Model, DecodeError> {
    let file = read_container(bytes)?;
    let Some(lsg) = file.entries.iter().find(|e| e.kind == LSG_SEGMENT) else { return fail("JT file has no scene graph") };
    let graph = read_scene_graph(&expand(bytes, lsg)?, file.major)?;
    let decode_entry = |i: usize| decode_shape(bytes, file.entries[i].offset + 24, file.major);

    // First pass: assume every shape decodes, to learn which ones are needed. Largest first keeps the cores evenly loaded.
    let mut wanted = Vec::new();
    let mut seen = vec![false; file.entries.len()];
    Walk::run(&graph, |id| {
        let &i = file.index.get(&id)?;
        if !std::mem::replace(&mut seen[i], true) { wanted.push(i); }
        Some(0)
    })?;
    wanted.sort_by_key(|&i| std::cmp::Reverse(file.entries[i].length));
    let mut ready: HashMap<usize, Decoded> = decode_all(&wanted, threads, decode_entry).into_iter().collect();

    // Second pass: build the parts, decoding alternatives for any shape that failed.
    let mut model = Model { version: file.version.clone(), ..Model::default() };
    let mut placed: HashMap<Guid, Option<u32>> = HashMap::new();
    let walk = Walk::run(&graph, |id| {
        if let Some(&known) = placed.get(&id) { return known; }
        let mesh = file.index.get(&id).and_then(|&i| match ready.remove(&i).unwrap_or_else(|| decode_entry(i)) {
            Ok(mesh) => mesh,
            Err(e) => {
                model.failed_shapes += 1;
                if model.warnings.len() < MAX_WARNINGS { model.warnings.push(format!("Shape {}: {e}", hex(&id))); }
                None
            }
        });
        let slot = mesh.map(|m| { model.meshes.push(Arc::new(m)); model.meshes.len() as u32 - 1 });
        placed.insert(id, slot);
        slot
    })?;
    let (parts, external, unit) = (walk.parts, walk.external, walk.unit as f32);
    model.parts = parts;
    if external > 0 { model.warnings.push(format!("{external} external JT partition(s) are referenced but not included in this file")); }
    for e in &file.entries {
        if e.kind == PMI_SEGMENT {
            // Unreadable annotations never cost the shapes.
            match expand(bytes, e).and_then(|d| read_pmi(&d)) {
                Ok(mut a) => {
                    if unit != 1.0 { for v in a.iter_mut().flat_map(|a| a.lines.iter_mut().chain(&mut a.triangles).chain(&mut a.frame)) { *v *= unit; } }
                    model.annotations.extend(a);
                    continue;
                }
                Err(e) => model.warnings.push(format!("Annotations: {e}")),
            }
        }
        if e.kind != LSG_SEGMENT && !SHAPE_SEGMENTS.contains(&e.kind.into()) { *model.unread_segments.entry(e.kind).or_default() += 1; }
    }
    if model.parts.is_empty() {
        let shapes = file.entries.iter().any(|e| SHAPE_SEGMENTS.contains(&e.kind.into()));
        if !shapes { return fail(format!("This JT {} file contains no tessellated geometry", file.version)); }
        let why = model.warnings.first().map_or(String::new(), |w| format!(": {w}"));
        return fail(format!("No triangle mesh could be decoded from JT {}{why}", file.version));
    }
    Ok(model)
}

fn hex(id: &Guid) -> String { id.iter().map(|b| format!("{b:02x}")).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn inches_become_millimetres() {
        let mut g = Graph { root: Some(0), ..Graph::default() };
        let mut shift = IDENTITY;
        shift[12] = 2.0;
        g.nodes.insert(0, Node { kind: PARTITION, ignore: false, attrs: vec![], children: vec![1] });
        g.nodes.insert(1, Node { kind: TRI_STRIP_NODE, ignore: false, attrs: vec![5], children: vec![] });
        g.attrs.insert(5, Attribute::Transform(shift));
        g.atoms.insert(7, Atom::Segment([1; 16], 6));
        g.atoms.insert(8, Atom::Text("JT_PROP_MEASUREMENT_UNITS".into()));
        g.atoms.insert(9, Atom::Text("Inches".into()));
        g.props.insert(1, vec![(6, 7), (8, 9)]);
        let walk = Walk::run(&g, |_| Some(0)).unwrap();
        let t = walk.parts[0].transform;
        assert_eq!((t[0], t[12], t[15], walk.unit), (25.4, 50.8, 1.0, 25.4));
    }
}
