//! Draws decoded models with WebGL2. Each file is uploaded once and stays on the graphics
//! card, so showing it again costs nothing.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use glow::HasContext;
use nexus_jt::Model;

use crate::agent::Placed;

const VERTEX: &str = "#version 300 es
layout(location=0) in vec3 aPosition;
layout(location=1) in vec3 aNormal;
uniform mat4 uProjection, uView, uModel;
out vec3 vNormal, vView;
void main(){
  vec4 view = uView * uModel * vec4(aPosition, 1.0);
  vView = view.xyz;
  vNormal = mat3(uView * uModel) * aNormal;
  gl_Position = uProjection * view;
}";
const FRAGMENT: &str = "#version 300 es
precision highp float;
uniform vec4 uColor;
uniform bool uFlat;
uniform float uOpacity;
in vec3 vNormal, vView;
out vec4 outColor;
void main(){
  if (uFlat) { outColor = uColor; return; }
  vec3 n = dot(vNormal, vNormal) > 0.0 ? normalize(vNormal) : normalize(cross(dFdx(vView), dFdy(vView)));
  vec3 eye = normalize(-vView);
  if (dot(n, eye) < 0.0) n = -n;
  // Two lamps above the viewer's shoulders and a soft light from everywhere, as bright as in the Default Viewer.
  vec3 left = vec3(-0.5774, 0.5774, 0.5774), right = vec3(0.5774);
  float fromLeft = 0.46 * max(dot(n, left), 0.0), fromRight = 0.68 * max(dot(n, right), 0.0);
  float shine = 0.366 * pow(max(dot(n, normalize(left + eye)), 0.0), 15.0) + 0.54 * pow(max(dot(n, normalize(right + eye)), 0.0), 15.0);
  outColor = vec4(uColor.rgb * (0.2075 + fromLeft + fromRight) + uColor.a * shine, uOpacity);
}";
/// The lens and first direction of the Default Viewer: from the top, X to the right.
const FIELD_OF_VIEW: f32 = 28.0 * std::f32::consts::PI / 180.0;
const HOME: (f32, f32) = (-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
/// The Default Viewer measures in metres, decoded files are in millimetres.
const MILLIMETRES: f32 = 1000.0;
/// Colors, with how much they shine.
const SELECTED: [f32; 4] = [0.85, 0.52, 0.165, 0.68];
const HOVERED: [f32; 4] = [0.855, 0.08, 0.082, 0.0];

type V3 = [f32; 3];
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn add(a: V3, b: V3, s: f32) -> V3 { [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s] }
fn length(a: V3) -> f32 { dot(a, a).sqrt() }

const EDGE: [f32; 4] = [0.08, 0.1, 0.12, 1.0];

struct Draw { first: i32, count: i32, transform: [f32; 16], color: [f32; 4], mesh: usize }

/// The lines of the edges of a file's meshes, over the same vertices. `ranges` is one per mesh.
struct Edges { vao: glow::VertexArray, buffer: glow::Buffer, ranges: Vec<(i32, i32)> }

/// Pairs of vertex numbers along the outline of a mesh and where its surface bends by more than 30 degrees.
fn feature_edges(positions: &[f32], indices: &[u32]) -> Vec<u32> {
    let corner = |i: u32| { let p = &positions[i as usize * 3..][..3]; [p[0], p[1], p[2]] };
    // Vertices are repeated where the shading changes, so edges are matched by where they are.
    let mut edges: HashMap<([u32; 3], [u32; 3]), ([u32; 2], V3, u32, bool)> = HashMap::new();
    for t in indices.chunks_exact(3) {
        let (a, b, c) = (corner(t[0]), corner(t[1]), corner(t[2]));
        let (u, v) = (add(b, a, -1.0), add(c, a, -1.0));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let size = length(n);
        if size == 0.0 { continue; }
        let n = n.map(|x| x / size);
        for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (p, q) = (corner(i).map(f32::to_bits), corner(j).map(f32::to_bits));
            let edge = edges.entry(if p < q { (p, q) } else { (q, p) }).or_insert(([i, j], n, 0, false));
            edge.2 += 1;
            // Neighbours may be wound either way.
            edge.3 |= dot(edge.1, n).abs() < 0.866;
        }
    }
    edges.into_values().filter(|e| e.2 == 1 || e.3).flat_map(|e| e.0).collect()
}
/// An annotation; the ranges are first vertex and count. `frame` holds the corners around its text.
struct Note { id: String, lines: (i32, i32), triangles: (i32, i32), frame: (i32, i32), corners: Vec<V3>, min: V3, max: V3 }
struct Gpu { vao: glow::VertexArray, buffers: [glow::Buffer; 2], draws: Vec<Draw>, notes: Vec<Note>, min: V3, max: V3, bytes: usize, meshes: Vec<Arc<nexus_jt::Mesh>>, edges: Option<Edges> }

/// The camera of the Default Viewer: scale and shift of the lens in x and y, and the view in millimetres.
struct DefaultViewer { lens: [f32; 4], view: [f32; 16] }

/// `center` and `radius` enclose everything in the picture. The rest is the engine's own camera, which
/// serves until the one of the Default Viewer is known.
struct Camera { yaw: f32, pitch: f32, distance: f32, radius: f32, center: V3, target: V3, default_viewer: Option<DefaultViewer>, following: bool }

fn transform(m: &[f32; 16], p: V3) -> V3 { [0, 1, 2].map(|k| m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2] + m[12 + k]) }
fn multiply(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] { std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum()) }

impl Camera {
    fn new() -> Self {
        Self { yaw: HOME.0, pitch: HOME.1, distance: 1.0, radius: 1.0, center: [0.0; 3], target: [0.0; 3], default_viewer: None, following: false }
    }
    fn basis(&self) -> (V3, V3, V3) {
        let ((sy, cy), (sp, cp)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        ([-sy, cy, 0.0], [-sp * cy, -sp * sy, cp], [cp * cy, cp * sy, sp])
    }
    fn matrices(&self, aspect: f32) -> ([f32; 16], [f32; 16]) {
        let (lens, view) = match &self.default_viewer {
            Some(s) if self.following => (s.lens, s.view),
            _ => {
                let (x, y, z) = self.basis();
                let eye = add(self.target, z, self.distance);
                let f = 1.0 / (FIELD_OF_VIEW / 2.0).tan();
                ([f / aspect, f, 0.0, 0.0], [x[0], y[0], z[0], 0.0, x[1], y[1], z[1], 0.0, x[2], y[2], z[2], 0.0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1.0])
            }
        };
        let depth = -transform(&view, self.center)[2];
        let far = (depth + self.radius * 1.1).max(self.radius * 0.001);
        let near = (depth - self.radius * 1.1).max(far / 5000.0);
        let d = 1.0 / (near - far);
        ([lens[0], 0.0, 0.0, 0.0, 0.0, lens[1], 0.0, 0.0, lens[2], lens[3], (far + near) * d, -1.0, 0.0, 0.0, 2.0 * far * near * d, 0.0], view)
    }

    /// Takes over the camera of the Default Viewer. Answers whether the picture changes.
    fn follow(&mut self, projection: &[f32], view: &[f32]) -> bool {
        let (Ok(p), Ok(mut v)) = (<[f32; 16]>::try_from(projection), <[f32; 16]>::try_from(view)) else { return false };
        let usable = p.iter().chain(&v).all(|n| n.is_finite()) && p[11] == -1.0 && p[0] > 0.0 && p[5] > 0.0 && v[15] == 1.0;
        if !usable { return false; }
        for n in &mut v[12..15] { *n *= MILLIMETRES; }
        let lens = [p[0], p[5], p[8], p[9]];
        if self.default_viewer.as_ref().is_some_and(|s| s.lens == lens && s.view == v) { return false; }
        self.default_viewer = Some(DefaultViewer { lens, view: v });
        self.following = true;
        true
    }

    /// Whether anything can be seen, and larger than a speck.
    fn sees_something(&self, aspect: f32) -> bool {
        let (projection, view) = self.matrices(aspect);
        let c = transform(&view, self.center);
        let (depth, r) = (-c[2], self.radius);
        let beside = |scale: f32, shift: f32, v: f32| (scale * v - shift * depth).abs() - depth > r * scale.hypot(1.0);
        depth + r > 0.0 && !beside(projection[0], projection[8], c[0]) && !beside(projection[5], projection[9], c[1]) && r * projection[5] > depth * 0.02
    }

    /// Fills the picture with this box, as the Default Viewer does.
    fn fit(&mut self, min: V3, max: V3, aspect: f32) {
        let half = add(max, min, -1.0).map(|v| v / 2.0);
        self.target = add(min, half, 1.0);
        let (x, y, z) = self.basis();
        let extent = |axis: V3| dot(axis.map(f32::abs), half);
        self.distance = (1.03 * extent(y).max(extent(x) / aspect) / (FIELD_OF_VIEW / 2.0).tan() + extent(z)).max(1e-6);
    }
}
/// What was clicked: a file's key and the number of its place, or an annotation's id.
#[derive(Debug, PartialEq)]
pub enum Picked { Part(String, usize), Annotation(String) }

pub struct Renderer {
    gl: glow::Context,
    program: glow::Program,
    uniforms: [Option<glow::UniformLocation>; 6],
    files: HashMap<String, Gpu>,
    shown: Vec<Placed>,
    /// Annotations.
    highlighted: HashSet<String>,
    hovered: Option<Picked>,
    /// Annotations that may be shown.
    listed: HashSet<String>,
    camera: Camera,
    size: (i32, i32),
    edges: bool,
}

fn drawable(m: &nexus_jt::Mesh) -> bool {
    let vertices = m.positions.len() / 3;
    vertices >= 3 && m.positions.len() % 3 == 0 && !m.indices.is_empty() && m.indices.len() % 3 == 0
        && (m.normals.is_empty() || m.normals.len() == m.positions.len())
        && m.positions.iter().chain(&m.normals).all(|v| v.is_finite()) && m.indices.iter().all(|&i| (i as usize) < vertices)
}

fn bytes<T: Copy>(data: &[T]) -> &[u8] {
    // Only used with f32 and u32, which have no padding.
    unsafe { std::slice::from_raw_parts(data.as_ptr().cast(), std::mem::size_of_val(data)) }
}

impl Renderer {
    pub fn new(gl: glow::Context) -> Result<Self, String> {
        unsafe {
            let program = gl.create_program()?;
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) { return Err(gl.get_shader_info_log(shader)); }
                gl.attach_shader(program, shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) { return Err(gl.get_program_info_log(program)); }
            let uniforms = ["uProjection", "uView", "uModel", "uColor", "uFlat", "uOpacity"].map(|n| gl.get_uniform_location(program, n));
            Ok(Self { gl, program, uniforms, files: HashMap::new(), shown: vec![], highlighted: HashSet::new(), hovered: None, listed: HashSet::new(), camera: Camera::new(), size: (1, 1), edges: false })
        }
    }

    /// Starts again on a new, empty graphics context.
    pub fn restart(&mut self, gl: glow::Context) -> Result<(), String> {
        let camera = std::mem::replace(&mut self.camera, Camera::new());
        *self = Self { size: self.size, camera, edges: self.edges, ..Self::new(gl)? };
        Ok(())
    }

    /// Turns the drawing of edges on or off. Answers whether it is on now.
    pub fn toggle_edges(&mut self) -> bool {
        self.edges = !self.edges;
        if self.edges {
            for key in self.files.keys().cloned().collect::<Vec<_>>() { self.build_edges(&key); }
        }
        self.edges
    }

    /// Only done once edges are wanted, so that they cost nothing otherwise.
    fn build_edges(&mut self, key: &str) {
        let gl = &self.gl;
        let Some(file) = self.files.get_mut(key).filter(|f| f.edges.is_none()) else { return };
        let (mut base, mut indices) = (0u32, Vec::new());
        let ranges = file.meshes.iter().map(|m| {
            if !drawable(m) { return (0, 0); }
            let first = indices.len();
            indices.extend(feature_edges(&m.positions, &m.indices).iter().map(|i| i + base));
            base += (m.positions.len() / 3) as u32;
            ((first * 4) as i32, (indices.len() - first) as i32)
        }).collect();
        unsafe {
            let (Ok(vao), Ok(buffer)) = (gl.create_vertex_array(), gl.create_buffer()) else { return };
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(file.buffers[0]));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(buffer));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes(&indices), glow::STATIC_DRAW);
            for (slot, offset) in [(0, 0), (1, 12)] {
                gl.enable_vertex_attrib_array(slot);
                gl.vertex_attrib_pointer_f32(slot, 3, glow::FLOAT, false, 24, offset);
            }
            gl.bind_vertex_array(None);
            file.bytes += indices.len() * 4;
            file.edges = Some(Edges { vao, buffer, ranges });
        }
    }

    pub fn has(&self, key: &str) -> bool { self.files.contains_key(key) }
    pub fn resize(&mut self, width: i32, height: i32) {
        // The first picture is arranged before the page has given it a size.
        let first = self.size == (1, 1);
        self.size = (width.max(1), height.max(1));
        if first { self.fit(); }
    }

    /// Puts a model on the graphics card. Returns how many parts can be drawn.
    pub fn upload(&mut self, key: &str, model: &Model) -> Result<usize, String> {
        self.remove(key);
        let (mut vertices, mut indices): (Vec<f32>, Vec<u32>) = (vec![], vec![]);
        let ranges: Vec<Option<(i32, i32)>> = model.meshes.iter().map(|m| {
            if !drawable(m) { return None; }
            let (base, first) = ((vertices.len() / 6) as u32, indices.len());
            for (i, p) in m.positions.chunks_exact(3).enumerate() {
                vertices.extend_from_slice(p);
                vertices.extend_from_slice(m.normals.get(i * 3..i * 3 + 3).unwrap_or(&[0.0; 3]));
            }
            indices.extend(m.indices.iter().map(|i| i + base));
            Some((i32::try_from(first * 4).ok()?, i32::try_from(m.indices.len()).ok()?))
        }).collect();
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let mut draws = Vec::new();
        for part in &model.parts {
            let Some((first, count)) = ranges[part.mesh as usize] else { continue };
            let t = &part.transform;
            for p in model.meshes[part.mesh as usize].positions.chunks_exact(3) {
                for k in 0..3 {
                    let v = t[k] * p[0] + t[4 + k] * p[1] + t[8 + k] * p[2] + t[12 + k];
                    min[k] = min[k].min(v);
                    max[k] = max[k].max(v);
                }
            }
            draws.push(Draw { first, count, transform: *t, color: part.color.unwrap_or([0.7, 0.73, 0.76, 1.0]), mesh: part.mesh as usize });
        }
        let notes = model.annotations.iter().map(|a| {
            let mut add_points = |points: &[f32]| {
                let first = vertices.len() / 6;
                for p in points.chunks_exact(3) { vertices.extend_from_slice(p); vertices.extend_from_slice(&[0.0; 3]); }
                (first as i32, (points.len() / 3) as i32)
            };
            let (lines, triangles, frame) = (add_points(&a.lines), add_points(&a.triangles), add_points(&a.frame));
            let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for p in a.lines.chunks_exact(3).chain(a.triangles.chunks_exact(3)) { for k in 0..3 { min[k] = min[k].min(p[k]); max[k] = max[k].max(p[k]); } }
            let corners = a.frame.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
            Note { id: a.id.clone(), lines, triangles, frame, corners, min, max }
        }).collect();
        let parts = draws.len();
        let gl = &self.gl;
        unsafe {
            let vao = gl.create_vertex_array()?;
            let buffers = [gl.create_buffer()?, gl.create_buffer()?];
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffers[0]));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&vertices), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(buffers[1]));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes(&indices), glow::STATIC_DRAW);
            for (slot, offset) in [(0, 0), (1, 12)] {
                gl.enable_vertex_attrib_array(slot);
                gl.vertex_attrib_pointer_f32(slot, 3, glow::FLOAT, false, 24, offset);
            }
            gl.bind_vertex_array(None);
            self.files.insert(key.to_owned(), Gpu { vao, buffers, draws, notes, min, max, bytes: (vertices.len() + indices.len()) * 4, meshes: model.meshes.clone(), edges: None });
        }
        if self.edges { self.build_edges(key); }
        Ok(parts)
    }

    pub fn remove(&mut self, key: &str) {
        let Some(old) = self.files.remove(key) else { return };
        unsafe {
            self.gl.delete_vertex_array(old.vao);
            for b in old.buffers { self.gl.delete_buffer(b); }
            if let Some(e) = old.edges {
                self.gl.delete_vertex_array(e.vao);
                self.gl.delete_buffer(e.buffer);
            }
        }
    }

    /// Frees files that are not in the picture while more than `limit` bytes are in use.
    pub fn free_above(&mut self, limit: usize) -> Vec<String> {
        let mut total: usize = self.files.values().map(|f| f.bytes).sum();
        let mut freed = Vec::new();
        for key in self.files.keys().filter(|k| !self.shown.iter().any(|p| p.file == **k)).cloned().collect::<Vec<_>>() {
            if total <= limit { break; }
            total -= self.files[&key].bytes;
            self.remove(&key);
            freed.push(key);
        }
        freed
    }

    /// Sets the picture. The engine's own camera moves only when a file or annotation was added.
    pub fn show(&mut self, shown: Vec<Placed>, highlighted: HashSet<String>, listed: HashSet<String>) {
        let new_note = |k: &String| self.files.get(k).is_some_and(|f| f.notes.iter().any(|n| listed.contains(&n.id) && !self.listed.contains(&n.id)));
        let spot = |p: &Placed| (p.file.clone(), p.at.map(f32::to_bits));
        let before: HashSet<_> = self.shown.iter().map(spot).collect();
        let (first, added) = (before.is_empty(), shown.iter().any(|p| !before.contains(&spot(p)) || new_note(&p.file)));
        (self.shown, self.highlighted, self.listed) = (shown, highlighted, listed);
        if first { (self.camera.yaw, self.camera.pitch) = HOME; }
        self.measure();
        if self.camera.following && added && !self.camera.sees_something(self.aspect()) { self.camera.following = false; }
        if added { self.fit(); }
    }

    fn aspect(&self) -> f32 { self.size.0 as f32 / self.size.1 as f32 }
    pub fn follow(&mut self, projection: &[f32], view: &[f32]) -> bool { self.camera.follow(projection, view) }
    pub fn follows(&self) -> bool { self.camera.default_viewer.is_some() }

    /// Marks what lies under the pointer. Answers whether that has changed.
    pub fn hover(&mut self, at: Option<(i32, i32)>) -> bool {
        let found = at.and_then(|(x, y)| self.pick(x, y));
        std::mem::replace(&mut self.hovered, found) != self.hovered
    }

    fn visible(&self) -> impl Iterator<Item = (&Placed, &Gpu)> {
        self.shown.iter().filter(|p| !p.hidden).filter_map(|p| Some((p, self.files.get(&p.file)?)))
    }
    fn notes<'a>(&'a self, file: &'a Gpu) -> impl Iterator<Item = &'a Note> { file.notes.iter().filter(|n| self.listed.contains(&n.id)) }
    pub fn note_count(&self) -> usize { self.visible().map(|(_, f)| self.notes(f).count()).sum() }

    /// Where the label of each annotation belongs, just above its text: id, x and y in pixels from the top left.
    pub fn label_places(&self) -> Vec<(&str, f32, f32)> {
        let (projection, view) = self.camera.matrices(self.aspect());
        let on_screen = |p: &V3| {
            let v = transform(&view, *p);
            let place = |k: usize| projection[8 + k] + projection[5 * k] * v[k] / v[2];
            (v[2] < 0.0).then(|| ((1.0 - place(0)) / 2.0 * self.size.0 as f32, (1.0 + place(1)) / 2.0 * self.size.1 as f32))
        };
        self.visible().flat_map(|(p, f)| self.notes(f).map(move |n| (p, n))).filter_map(|(part, n)| {
            let corners = n.corners.iter().map(|c| on_screen(&transform(&part.at, *c))).collect::<Option<Vec<_>>>().filter(|c| !c.is_empty())?;
            Some((n.id.as_str(), corners.iter().map(|c| c.0).sum::<f32>() / corners.len() as f32, corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min)))
        }).collect()
    }

    /// Files, parts and triangles in the picture.
    pub fn counts(&self) -> (usize, usize, usize) {
        let mut files = HashSet::new();
        let (parts, triangles) = self.visible().filter(|(_, f)| !f.draws.is_empty()).fold((0, 0), |(p, t), (part, g)| {
            files.insert(&part.file);
            (p + g.draws.len(), t + g.draws.iter().map(|d| d.count as usize / 3).sum::<usize>())
        });
        (files.len(), parts, triangles)
    }

    /// The box around these boxes, each at its place.
    fn bounds<'a>(boxes: impl Iterator<Item = (&'a Placed, &'a V3, &'a V3)>) -> Option<(V3, V3)> {
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for (part, low, high) in boxes.filter(|b| b.1[0] <= b.2[0]) {
            for corner in 0..8 {
                let p = transform(&part.at, [0, 1, 2].map(|k| if corner >> k & 1 == 0 { low[k] } else { high[k] }));
                for k in 0..3 { min[k] = min[k].min(p[k]); max[k] = max[k].max(p[k]); }
            }
        }
        min[0].is_finite().then_some((min, max))
    }
    fn everything(&self) -> Option<(V3, V3)> {
        Self::bounds(self.visible().flat_map(|(p, f)| std::iter::once((p, &f.min, &f.max)).chain(self.notes(f).map(move |n| (p, &n.min, &n.max)))))
    }
    fn measure(&mut self) {
        let Some((min, max)) = self.everything() else { return };
        self.camera.center = [0, 1, 2].map(|k| (min[k] + max[k]) / 2.0);
        self.camera.radius = (length(add(max, min, -1.0)) / 2.0).max(1e-6);
    }
    /// Annotations count only when there are no parts, because the Default Viewer arranges its picture by the parts.
    fn fit(&mut self) {
        let parts = Self::bounds(self.visible().map(|(p, f)| (p, &f.min, &f.max)));
        let aspect = self.aspect();
        if let Some((min, max)) = parts.or_else(|| self.everything()) { self.camera.fit(min, max, aspect); }
    }
    pub fn reset_view(&mut self) { (self.camera.yaw, self.camera.pitch) = HOME; self.fit(); }
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.camera.yaw -= dx * 0.008;
        self.camera.pitch = (self.camera.pitch + dy * 0.008).clamp(-HOME.1, HOME.1);
    }
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let (right, up, _) = self.camera.basis();
        let scale = 2.0 * self.camera.distance * (FIELD_OF_VIEW / 2.0).tan() / self.size.1 as f32;
        self.camera.target = add(add(self.camera.target, right, -dx * scale), up, dy * scale);
    }
    pub fn zoom(&mut self, factor: f32) {
        self.camera.distance = (self.camera.distance * factor).clamp(self.camera.radius * 0.01, self.camera.radius * 50.0);
    }

    fn draw(&self, pick: bool) {
        let gl = &self.gl;
        let [projection_at, view_at, model_at, color_at, flat_at, opacity_at] = &self.uniforms;
        let (projection, view) = self.camera.matrices(self.aspect());
        unsafe {
            gl.viewport(0, 0, self.size.0, self.size.1);
            // The page puts the background of the Default Viewer behind the picture.
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.enable(glow::DEPTH_TEST);
            // Of faces in the same place the last one is seen, as in the Default Viewer.
            gl.depth_func(glow::LEQUAL);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(self.program));
            gl.uniform_matrix_4_f32_slice(projection_at.as_ref(), false, &projection);
            gl.uniform_matrix_4_f32_slice(view_at.as_ref(), false, &view);
            gl.uniform_1_f32(opacity_at.as_ref(), 1.0);
            let mut see_through = Vec::new();
            // Numbered in the order of `targets`.
            let mut number = 0u32;
            let mut next_id = || { number += 1; let b = number.to_le_bytes().map(|b| f32::from(b) / 255.0); [b[0], b[1], b[2], 1.0] };
            for (part, file) in self.visible() {
                let hovered = !pick && matches!(&self.hovered, Some(Picked::Part(file, place)) if *file == part.file && *place == part.place);
                let highlight = hovered || !pick && part.highlighted;
                gl.uniform_1_i32(flat_at.as_ref(), i32::from(pick));
                // Stage parts share surfaces; pull the selected one forward so its highlight is solid.
                let edges = file.edges.as_ref().filter(|_| self.edges && !pick);
                // Faces step back a little where edges are drawn on them.
                let offset = if highlight { Some((-2.0, -8.0)) } else { edges.map(|_| (1.0, 1.0)) };
                if let Some((factor, units)) = offset { gl.enable(glow::POLYGON_OFFSET_FILL); gl.polygon_offset(factor, units); } else { gl.disable(glow::POLYGON_OFFSET_FILL); }
                gl.bind_vertex_array(Some(file.vao));
                let id = next_id();
                for d in &file.draws {
                    if !pick && !highlight && d.color[3] < 1.0 {
                        let middle = transform(&view, transform(&part.at, [0, 1, 2].map(|k| (file.min[k] + file.max[k]) / 2.0)));
                        see_through.push((middle[2], file.vao, multiply(&part.at, &d.transform), d));
                        continue;
                    }
                    let c = if pick { id } else if hovered { HOVERED } else if highlight { SELECTED } else { [d.color[0], d.color[1], d.color[2], 1.0] };
                    gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &multiply(&part.at, &d.transform));
                    gl.uniform_4_f32(color_at.as_ref(), c[0], c[1], c[2], c[3]);
                    gl.draw_elements(glow::TRIANGLES, d.count, glow::UNSIGNED_INT, d.first);
                }
                gl.uniform_1_i32(flat_at.as_ref(), 1);
                if let Some(e) = edges {
                    gl.bind_vertex_array(Some(e.vao));
                    gl.uniform_4_f32(color_at.as_ref(), EDGE[0], EDGE[1], EDGE[2], EDGE[3]);
                    for d in &file.draws {
                        let (first, count) = e.ranges[d.mesh];
                        gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &multiply(&part.at, &d.transform));
                        gl.draw_elements(glow::LINES, count, glow::UNSIGNED_INT, first);
                    }
                    gl.bind_vertex_array(Some(file.vao));
                }
                gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &part.at);
                for n in self.notes(file) {
                    let id = next_id();
                    let c = if pick { id } else if matches!(&self.hovered, Some(Picked::Annotation(i)) if *i == n.id) { HOVERED } else if self.highlighted.contains(&n.id) { [0.9, 0.4, 0.0, 1.0] } else { [0.05, 0.2, 0.5, 1.0] };
                    gl.uniform_4_f32(color_at.as_ref(), c[0], c[1], c[2], c[3]);
                    gl.draw_arrays(glow::LINES, n.lines.0, n.lines.1);
                    gl.draw_arrays(glow::TRIANGLES, n.triangles.0, n.triangles.1);
                    // Letters are thin; the whole field around them can be clicked.
                    if pick { gl.draw_arrays(glow::TRIANGLE_FAN, n.frame.0, n.frame.1); }
                }
            }
            // After everything solid, the farthest first.
            see_through.sort_by(|a, b| a.0.total_cmp(&b.0));
            gl.disable(glow::POLYGON_OFFSET_FILL);
            gl.uniform_1_i32(flat_at.as_ref(), 0);
            gl.enable(glow::BLEND);
            gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            for (_, vao, model, d) in see_through {
                gl.bind_vertex_array(Some(vao));
                gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &model);
                gl.uniform_4_f32(color_at.as_ref(), d.color[0], d.color[1], d.color[2], 1.0);
                gl.uniform_1_f32(opacity_at.as_ref(), d.color[3]);
                gl.draw_elements(glow::TRIANGLES, d.count, glow::UNSIGNED_INT, d.first);
            }
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(None);
        }
    }

    pub fn paint(&self) { self.draw(false); }

    /// The pixel at a position measured from the top left, drawn off screen.
    fn sample(&self, x: i32, y: i32, pick: bool) -> [u8; 4] {
        let (gl, (w, h)) = (&self.gl, self.size);
        let mut pixel = [0; 4];
        if x < 0 || y < 0 || x >= w || y >= h { return pixel; }
        unsafe {
            let (Ok(target), Ok(color), Ok(depth)) = (gl.create_framebuffer(), gl.create_renderbuffer(), gl.create_renderbuffer()) else { return pixel };
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target));
            for (buffer, format, place) in [(color, glow::RGBA8, glow::COLOR_ATTACHMENT0), (depth, glow::DEPTH_COMPONENT24, glow::DEPTH_ATTACHMENT)] {
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(buffer));
                gl.renderbuffer_storage(glow::RENDERBUFFER, format, w, h);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, place, glow::RENDERBUFFER, Some(buffer));
            }
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(x, h - 1 - y, 1, 1);
            self.draw(pick);
            gl.disable(glow::SCISSOR_TEST);
            gl.read_pixels(x, h - 1 - y, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut pixel)));
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_framebuffer(target);
            gl.delete_renderbuffer(color);
            gl.delete_renderbuffer(depth);
        }
        pixel
    }

    /// The part or annotation at this position.
    pub fn pick(&self, x: i32, y: i32) -> Option<Picked> {
        let [r, g, b, _] = self.sample(x, y, true);
        let index = u32::from_le_bytes([r, g, b, 0]).checked_sub(1)?;
        let mut targets = self.visible().flat_map(|(p, f)| std::iter::once(Picked::Part(p.file.clone(), p.place)).chain(self.notes(f).map(|n| Picked::Annotation(n.id.clone()))));
        targets.nth(index as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PART: (V3, V3) = ([0.0, 0.0, 0.0], [131.0, 231.0, 36.0]);
    const ASPECT: f32 = 306.0 / 336.0;

    #[test]
    fn edges_are_the_outline_and_the_folds() {
        let flat = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        let square = [0, 1, 2, 0, 2, 3];
        assert_eq!(feature_edges(&flat, &square).len(), 4 * 2, "the diagonal is not an edge");
        let mut folded = flat;
        folded[11] = 1.0;
        assert_eq!(feature_edges(&folded, &square).len(), 5 * 2);
    }

    fn camera() -> Camera {
        let mut c = Camera::new();
        (c.center, c.radius) = ([65.5, 115.5, 18.0], 134.0);
        c.fit(PART.0, PART.1, ASPECT);
        c
    }
    /// As measured in the Default Viewer for the same part.
    fn default_viewer(z: f32) -> ([f32; 16], [f32; 16]) {
        let mut projection = [0.0; 16];
        (projection[0], projection[5], projection[10], projection[11], projection[14]) = (4.01078 / ASPECT, 4.01078, -1.18, -1.0, -0.1);
        (projection, [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -0.0655, -0.1155, z, 1.])
    }
    fn close(a: &[f32], b: &[f32], by: f32) { for (a, b) in a.iter().zip(b) { assert!((a - b).abs() < by, "{a} is not {b}"); } }

    #[test] fn first_picture_is_the_one_of_the_default_viewer() {
        let (projection, view) = camera().matrices(ASPECT);
        let (p, mut v) = default_viewer(-0.5132);
        for n in &mut v[12..15] { *n *= 1000.0; }
        close(&view, &v, 0.2);
        close(&[projection[0], projection[5]], &[p[0], p[5]], 0.001);
    }

    #[test] fn follows_the_default_viewer_camera_in_millimetres() {
        let mut c = camera();
        let (p, v) = default_viewer(-0.3);
        assert!(c.follow(&p, &v));
        assert!(!c.follow(&p, &v), "nothing has changed");
        assert_eq!(c.matrices(ASPECT).1[14], -300.0);
        let mut flat = p;
        flat[11] = 0.0;
        assert!(!c.follow(&flat, &default_viewer(-0.9).1) && !c.follow(&p[..4], &v), "not a camera that can be followed");
        assert_eq!(c.matrices(ASPECT).1[14], -300.0);
    }

    #[test] fn notices_a_default_viewer_camera_that_looks_elsewhere() {
        let mut c = camera();
        assert!(c.sees_something(ASPECT));
        let (p, mut v) = default_viewer(-0.3);
        c.follow(&p, &v);
        assert!(c.sees_something(ASPECT), "close up");
        v[12] += 3.0;
        c.follow(&p, &v);
        assert!(!c.sees_something(ASPECT), "beside it");
        let (p, v) = default_viewer(-900.0);
        c.follow(&p, &v);
        assert!(!c.sees_something(ASPECT), "a speck");
    }
}
