//! Product and manufacturing information: dimensions, notes, tolerances and surface finishes.
//! JT 10 keeps each one as ready-made 3D lines, triangles and text shapes.

use std::collections::HashMap;

use crate::reader::{fail, need, Reader, Res};

/// One dimension, note, tolerance frame, ... in the coordinates of its file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Annotation {
    /// The CAD system's id, which the server uses too.
    pub id: String,
    pub name: String,
    /// Start and end point of every line.
    pub lines: Vec<f32>,
    /// Three points for every triangle of the texts and arrowheads.
    pub triangles: Vec<f32>,
    /// The four corners around the text, in order. Empty without text.
    pub frame: Vec<f32>,
}

const MAX_FLOATS: usize = 30_000_000;
const ASSOCIATION: usize = 20;
const VIEW: usize = 76;

type Point = [f32; 3];
struct Text { code: Option<u16>, x: f32, y: f32 }
struct Entity { origin: Point, across: Point, up: Point, texts: Vec<Text>, out: Annotation }
/// Triangle strips with 2 or 3 numbers per point.
struct Shape { size: usize, strips: Vec<usize>, order: Vec<usize>, points: Vec<f32> }

fn floats(r: &mut Reader) -> Res<Vec<f32>> {
    let n = r.count(4)?;
    let v = (0..n).map(|_| r.f32()).collect::<Res<Vec<_>>>()?;
    need(v.iter().all(|x| x.is_finite()), "Bad PMI coordinate")?;
    Ok(v)
}
fn ints(r: &mut Reader) -> Res<Vec<usize>> {
    let n = r.count(4)?;
    (0..n).map(|_| usize::try_from(r.i32()?).or_else(|_| fail("Bad PMI number"))).collect()
}
fn shorts(r: &mut Reader) -> Res<Vec<u16>> { let n = r.count(2)?; (0..n).map(|_| r.u16()).collect() }
fn point(r: &mut Reader) -> Res<Point> { Ok([r.f32()?, r.f32()?, r.f32()?]) }

fn properties(r: &mut Reader, mut found: impl FnMut(&str, String)) -> Res<()> {
    for _ in 0..r.count(10)? {
        let key = r.string()?;
        r.skip(1)?;
        let value = r.string()?;
        r.skip(1)?;
        found(&key, value);
    }
    Ok(())
}

/// One entry per owner; owners without a shape have none.
fn shapes(r: &mut Reader) -> Res<Vec<Option<Shape>>> {
    if r.u8()? == 0 { return Ok(vec![]); }
    let owners = r.i32()?;
    let sizes = ints(r)?;
    need(owners >= 0 && sizes.len() == owners as usize, "Bad PMI shape count")?;
    ints(r)?;
    let dimensions = ints(r)?;
    need(dimensions.len() == sizes.iter().filter(|n| **n > 0).count(), "Bad PMI shape list")?;
    let mut dimensions = dimensions.into_iter();
    sizes.into_iter().map(|n| {
        let Some(size) = (n > 0).then(|| dimensions.next()).flatten() else { return Ok(None) };
        need(size == 2 || size == 3, "Bad PMI shape")?;
        ints(r)?;
        let (strips, order, points) = (ints(r)?, ints(r)?, floats(r)?);
        if size == 3 { floats(r)?; }
        let sound = points.len() % size == 0 && order.iter().all(|&i| i < points.len() / size)
            && strips.windows(2).all(|w| w[0] <= w[1]) && strips.last().is_none_or(|&end| end <= order.len());
        need(sound, "Bad PMI shape")?;
        Ok(Some(Shape { size, strips, order, points }))
    }).collect()
}

impl Shape {
    fn triangles(&self, out: &mut Vec<f32>, place: impl Fn(&[f32]) -> Point) -> Res<()> {
        for strip in self.strips.windows(2) {
            for t in self.order[strip[0]..strip[1]].windows(3) {
                // Fans are stored as strips that keep going back to one point.
                if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] { continue; }
                for &i in t { out.extend(place(&self.points[i * self.size..][..self.size])); }
            }
        }
        need(out.len() <= MAX_FLOATS, "PMI is too large")
    }
}

fn entity(r: &mut Reader, strings: &[String]) -> Res<Entity> {
    let name = usize::try_from(r.i32()?).ok().and_then(|i| strings.get(i)).cloned().unwrap_or_default();
    r.skip(1)?;
    let (origin, across, up) = (point(r)?, point(r)?, point(r)?);
    r.skip(5)?;
    let mut texts = Vec::new();
    for _ in 0..r.count(48)? {
        let string = usize::try_from(r.i32()?).ok().and_then(|i| strings.get(i));
        r.skip(12)?;
        let (x, y) = (r.f32()?, r.f32()?);
        r.skip(16)?;
        ints(r)?;
        floats(r)?;
        texts.push(Text { code: string.and_then(|s| s.encode_utf16().next()), x, y });
    }
    let bounds = ints(r)?;
    shorts(r)?;
    shorts(r)?;
    let points = floats(r)?;
    let sound = points.len() % 3 == 0 && bounds.windows(2).all(|w| w[0] <= w[1]) && bounds.last().is_none_or(|&end| end <= points.len() / 3);
    need(sound, "Bad PMI line")?;
    let mut lines = Vec::new();
    for line in bounds.windows(2) {
        for p in points[line[0] * 3..line[1] * 3].chunks_exact(3).collect::<Vec<_>>().windows(2) { lines.extend_from_slice(p[0]); lines.extend_from_slice(p[1]); }
    }
    let mut id = String::new();
    properties(r, |key, value| if key == "UUID" { id = value; })?;
    r.skip(14)?;
    let minus = |a: Point| [a[0] - origin[0], a[1] - origin[1], a[2] - origin[2]];
    Ok(Entity { origin, across: minus(across), up: minus(up), texts, out: Annotation { id, name, lines, ..Annotation::default() } })
}

/// Reads an expanded PMI segment. Annotations without an id or a picture are left out.
pub(crate) fn read_pmi(data: &[u8]) -> Res<Vec<Annotation>> {
    let mut r = Reader::new(data, 0);
    let end = r.count(1)? + 4;
    r = Reader::new(&data[..end], 4);
    // Element type and id, then a version and an empty field.
    r.skip(21)?;
    need(r.u8()? == 2, "This PMI version is not supported")?;
    r.skip(6)?;
    let n = r.count(ASSOCIATION)?;
    r.skip(n * ASSOCIATION)?;
    need(r.i32()? == 0, "PMI user attributes are not supported")?;
    let strings = (0..r.count(4)?).map(|_| r.string()).collect::<Res<Vec<_>>>()?;
    for _ in 0..r.count(VIEW)? { r.skip(VIEW)?; properties(&mut r, |_, _| {})?; }
    let mut entities = (0..r.count(70)?).map(|_| entity(&mut r, &strings)).collect::<Res<Vec<_>>>()?;

    let arrows = shapes(&mut r)?;
    for (e, arrow) in entities.iter_mut().zip(&arrows) {
        if let Some(a) = arrow { need(a.size == 3, "Bad PMI arrow")?; a.triangles(&mut e.out.triangles, |p| [p[0], p[1], p[2]])?; }
    }
    for _ in 0..r.count(4)? { ints(&mut r)?; }
    // CAD tags, whose length includes itself.
    if r.u8()? != 0 { let n = r.i32()?; need(n >= 4, "Bad PMI tags")?; r.skip(n as usize - 4)?; }
    let mut letters: HashMap<u16, Shape> = HashMap::new();
    for _ in 0..r.count(9)? {
        r.string()?;
        let codes = shorts(&mut r)?;
        letters.extend(codes.into_iter().zip(shapes(&mut r)?).filter_map(|(code, s)| Some((code, s?))).filter(|(_, s)| s.size == 2));
    }

    let mut total = 0;
    for e in &mut entities {
        let (o, a, u) = (e.origin, e.across, e.up);
        let place = |x: f32, y: f32| [0, 1, 2].map(|k| o[k] + a[k] * x + u[k] * y);
        let (mut min, mut max) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for t in &e.texts {
            let Some(s) = t.code.and_then(|c| letters.get(&c)) else { continue };
            for p in s.points.chunks_exact(2) {
                let p = [p[0] + t.x, p[1] + t.y];
                for k in 0..2 { min[k] = min[k].min(p[k]); max[k] = max[k].max(p[k]); }
            }
            s.triangles(&mut e.out.triangles, |p| place(p[0] + t.x, p[1] + t.y))?;
        }
        if min[0] < max[0] { e.out.frame = [(min[0], min[1]), (max[0], min[1]), (max[0], max[1]), (min[0], max[1])].iter().flat_map(|c| place(c.0, c.1)).collect(); }
        total += e.out.triangles.len();
        need(total <= MAX_FLOATS, "PMI is too large")?;
    }
    let finite = |a: &Annotation| a.triangles.iter().chain(&a.frame).all(|x| x.is_finite());
    Ok(entities.into_iter().map(|e| e.out).filter(|a| !a.id.is_empty() && !(a.lines.is_empty() && a.triangles.is_empty()) && finite(a)).collect())
}
