//! The engine inside the page. [`agent`] decides, [`renderer`] draws, and `page.js` only connects
//! them to the page. It is one WebAssembly file, used by the page and by its decoding threads.

pub mod agent;
pub mod performance;
pub mod renderer;

#[cfg(target_arch = "wasm32")]
mod page {
    use std::collections::{HashMap, HashSet};

    use nexus_jt::Model;
    use serde_json::{json, Value};
    use wasm_bindgen::prelude::*;

    use crate::agent::{file_name, url_encode, Agent, Do, Placed};
    use crate::performance::{PerformanceAgent, Shown};
    use crate::renderer::{Picked, Renderer};

    /// Meshes kept on the graphics card, and decoded meshes waiting to be shown, each.
    const MEMORY_LIMIT: usize = 1_000_000_000;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = performance)]
        fn now() -> f64;
    }

    /// Used on background threads. The result is a compact copy of the meshes for [`Engine::decoded`].
    #[wasm_bindgen]
    pub fn decode(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
        let model = nexus_jt::decode_with_threads(bytes, 1).map_err(|e| JsError::new(&e.to_string()))?;
        Ok(nexus_knowledge::encode_saved(&model))
    }

    #[wasm_bindgen]
    pub struct Engine {
        agent: Agent,
        renderer: Renderer,
        performance: PerformanceAgent,
        /// Decoded, but not needed on the graphics card yet.
        models: HashMap<String, Model>,
        /// Files being downloaded or decoded.
        busy: HashSet<String>,
    }

    fn size(m: &Model) -> usize {
        m.meshes.iter().map(|m| (m.positions.len() + m.normals.len() + m.indices.len()) * 4).sum::<usize>()
            + m.annotations.iter().map(|a| (a.lines.len() + a.triangles.len()) * 4).sum::<usize>()
    }

    /// Every method that changes something answers with what the page has to do next, as JSON.
    #[wasm_bindgen]
    impl Engine {
        #[wasm_bindgen(constructor)]
        pub fn new(gl: web_sys::WebGl2RenderingContext) -> Result<Engine, JsError> {
            let renderer = Renderer::new(glow::Context::from_webgl2_context(gl)).map_err(|e| JsError::new(&e))?;
            Ok(Self { agent: Agent::default(), renderer, performance: PerformanceAgent::default(), models: HashMap::new(), busy: HashSet::new() })
        }

        /// The browser took the graphics card away and gave it back empty.
        pub fn restored(&mut self, gl: web_sys::WebGl2RenderingContext) -> Result<String, JsError> {
            self.renderer.restart(glow::Context::from_webgl2_context(gl)).map_err(|e| JsError::new(&e))?;
            let models = &self.models;
            let actions = self.agent.fetch_again(|key| !models.contains_key(key));
            Ok(self.carry_out(actions))
        }

        pub fn response(&mut self, body: &str) -> String { let d = self.agent.response(body); self.carry_out(d) }
        pub fn report(&mut self, report: &str) -> String { let d = self.agent.page_report(&serde_json::from_str(report).unwrap_or_default()); self.carry_out(d) }
        pub fn row_clicked(&mut self, row: &str) -> String { let d = self.agent.row_clicked(&serde_json::from_str(row).unwrap_or_default()); self.carry_out(d) }
        pub fn toggle_view(&mut self) -> String { let d = self.agent.toggle_view(); self.carry_out(d) }
        pub fn clicked(&mut self, x: i32, y: i32) -> String {
            let d = match self.renderer.pick(x, y) {
                Some(Picked::Annotation(id)) => self.agent.annotation_clicked(&id),
                Some(Picked::Part(file, place)) => self.agent.part_clicked(Some((&file, place))),
                None => self.agent.part_clicked(None),
            };
            self.carry_out(d)
        }

        pub fn decoded(&mut self, key: &str, meshes: &[u8]) -> String {
            let Some(model) = nexus_knowledge::decode_saved(meshes) else { return self.missing(key) };
            self.busy.remove(key);
            self.models.insert(key.to_owned(), model);
            let actions = self.agent.file_ready(key, false);
            let result = self.carry_out(actions);
            if self.models.values().map(size).sum::<usize>() > MEMORY_LIMIT && self.models.remove(key).is_some() { self.agent.file_missing(key); }
            result
        }
        pub fn undecodable(&mut self, key: &str, reason: &str) -> String {
            self.busy.remove(key);
            // Assembly files hold structure only, by design.
            if reason.contains("no tessellated geometry") {
                self.models.insert(key.to_owned(), Model::default());
                let actions = self.agent.file_ready(key, true);
                return self.carry_out(actions);
            }
            self.agent.file_unreadable(key);
            self.carry_out(vec![])
        }
        pub fn missing(&mut self, key: &str) -> String {
            self.busy.remove(key);
            self.agent.file_missing(key);
            self.carry_out(vec![])
        }

        /// Shows one JT file by itself, without any structure from a server. Used by the file viewer.
        pub fn open(&mut self, bytes: &[u8]) -> Result<String, JsError> {
            const KEY: &str = "local";
            let model = nexus_jt::decode_with_threads(bytes, 1).map_err(|e| JsError::new(&e.to_string()))?;
            self.renderer.upload(KEY, &model).map_err(|e| JsError::new(&e))?;
            let mut at = [0.0; 16];
            for i in [0, 5, 10, 15] { at[i] = 1.0; }
            // Emptied first, so that the camera starts again for the new file.
            self.renderer.show(vec![], HashSet::new(), HashSet::new());
            let listed = model.annotations.iter().map(|a| a.id.clone()).collect();
            self.renderer.show(vec![Placed { file: KEY.into(), place: 0, at, hidden: false, highlighted: false }], HashSet::new(), listed);
            let (_, parts, triangles) = self.renderer.counts();
            Ok(json!({ "version": model.version, "parts": parts, "triangles": triangles, "annotations": self.renderer.note_count(), "warnings": model.warnings }).to_string())
        }

        pub fn resize(&mut self, width: i32, height: i32) { self.renderer.resize(width, height); }
        pub fn paint(&self) { self.renderer.paint(); }

        /// `eye` is one entry of a report.
        pub fn eye_clicked(&mut self, eye: &str, now: f64) -> String {
            self.performance.eye_clicked(now);
            let d = self.agent.eye_clicked(&serde_json::from_str(eye).unwrap_or_default());
            self.carry_out(d)
        }
        pub fn clicks_over(&mut self) -> String { let d = self.agent.clicks_over(); self.carry_out(d) }
        pub fn other_click(&mut self, now: f64) { self.performance.other_click(now); }
        pub fn touched(&mut self, now: f64) { self.performance.touched(now); }
        pub fn default_viewer_received(&mut self, now: f64) { self.performance.default_viewer_received(now); }
        /// Time spent on rendering, in milliseconds.
        pub fn default_viewer_worked(&mut self, ms: f64) { self.performance.default_viewer_worked(ms); }
        pub fn nexus_worked(&mut self, ms: f64) { self.performance.nexus_worked(ms); }
        pub fn requested(&mut self, from: f64, to: f64, for_files: bool) { self.performance.requested(from, to, for_files); }
        pub fn default_viewer_drew(&mut self, now: f64) -> bool { self.performance.default_viewer_drew(now) }
        pub fn nexus_drew(&mut self, now: f64) -> bool {
            let ((files, _, triangles), (loading, unreadable)) = (self.renderer.counts(), self.agent.waiting());
            self.performance.nexus_drew(now, Shown { files, triangles, annotations: self.renderer.note_count() }, loading, unreadable)
        }
        /// Lines of text, as JSON.
        pub fn times(&self) -> String { self.performance.report().to_string() }
        /// The names of the characteristics and where they belong in the picture: `[[name, x, y, selected]]`.
        /// `letter` is the size of one letter of a label in pixels.
        pub fn labels(&mut self, letter: f32) -> String {
            let highlighted = self.agent.highlighted();
            let mut places = self.renderer.label_places();
            // Too many to read, and to arrange on every frame: only the selected ones.
            if places.len() > 150 { places.retain(|p| highlighted.contains(p.0)); }
            places.sort_by(|a, b| b.2.total_cmp(&a.2));
            let mut taken: Vec<(f32, f32, f32)> = Vec::new();
            let mut labels = Vec::new();
            for (id, x, mut y) in places {
                let name = self.agent.label(id);
                if name.is_empty() { continue; }
                let (half, height) = ((name.len() as f32 + 2.0) * letter / 2.0, letter * 2.4);
                // From the bottom up, a label that would cover another one moves above it.
                while let Some(other) = taken.iter().find(|t| (t.0 - x).abs() < t.2 + half && (t.1 - y).abs() < height * 0.99) { y = other.1 - height; }
                taken.push((x, y, half));
                labels.push(json!([name, x, y, highlighted.contains(id)]));
            }
            Value::from(labels).to_string()
        }
        /// The camera of the Default Viewer, as it hands it to the graphics card. Answers whether the picture changes.
        pub fn follow(&mut self, projection: &[f32], view: &[f32]) -> bool { self.renderer.follow(projection, view) }
        /// Whether the Default Viewer moves the camera. Until then the engine has its own.
        pub fn follows(&self) -> bool { self.renderer.follows() }
        pub fn hover(&mut self, x: i32, y: i32) -> bool { self.renderer.hover(Some((x, y))) }
        pub fn hover_over(&mut self) -> bool { self.renderer.hover(None) }

        pub fn orbit(&mut self, x: f32, y: f32) { self.renderer.orbit(x, y); }
        pub fn pan(&mut self, x: f32, y: f32) { self.renderer.pan(x, y); }
        pub fn zoom(&mut self, factor: f32) { self.renderer.zoom(factor); }
        pub fn reset_view(&mut self) { self.renderer.reset_view(); }
        pub fn toggle_edges(&mut self) -> bool { self.renderer.toggle_edges() }

        fn carry_out(&mut self, actions: Vec<Do>) -> String {
            let (mut downloads, mut rows, mut draw) = (Vec::new(), Value::Null, false);
            for action in actions {
                match action {
                    Do::Download { key, ticket, wanted } => {
                        // A file already on its way is only moved to the front.
                        let url = self.busy.insert(key.clone())
                            .then(|| format!("fms/fmsdownload/{}?ticket={}", url_encode(&file_name(&key)), url_encode(&ticket)));
                        if url.is_some() || wanted { downloads.push(json!({ "key": key, "url": url, "wanted": wanted })); }
                    }
                    Do::Draw => draw = true,
                    Do::SelectRows(r) => rows = r,
                }
            }
            let mut problem = Value::Null;
            if draw {
                let start = now();
                let drawn = self.agent.drawn();
                for key in &drawn {
                    if self.renderer.has(key) { continue; }
                    let Some(model) = self.models.remove(key) else { continue };
                    if let Err(e) = self.renderer.upload(key, &model) { problem = json!(e); }
                }
                let (placed, highlighted) = (self.agent.placed(), self.agent.highlighted());
                self.renderer.show(placed, highlighted, self.agent.annotations());
                for key in self.renderer.free_above(MEMORY_LIMIT) { self.agent.file_missing(&key); }
                self.performance.nexus_worked(now() - start);
            }
            let ((files, parts, triangles), (loading, unreadable)) = (self.renderer.counts(), self.agent.waiting());
            json!({ "downloads": downloads, "rows": rows, "paint": draw, "problem": problem, "shown": !self.agent.drawn().is_empty(),
                "dismissed": self.agent.dismissed(), "files": files, "parts": parts, "triangles": triangles, "annotations": self.renderer.note_count(), "loading": loading, "unreadable": unreadable }).to_string()
        }
    }
}
