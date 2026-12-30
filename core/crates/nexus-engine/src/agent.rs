//! Decides what to download, draw and select, from the server's responses, the eye icons on the
//! page and clicks. It has no window or graphics code; the caller carries out each [`Do`].

use std::collections::{HashMap, HashSet};

use nexus_network::{file_key, NetworkMap};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// `wanted` is false for files fetched ahead, before anyone has asked to see them.
    Download { key: String, ticket: String, wanted: bool },
    /// The files to draw, or which of them are hidden or highlighted, have changed.
    Draw,
    /// Click these lines in the page's trees: `[{"u": uid, "n": name}]`.
    SelectRows(Value),
}

/// A file at one of its places in the product.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub file: String,
    pub place: usize,
    /// Column-major, in millimetres.
    pub at: [f32; 16],
    pub hidden: bool,
    pub highlighted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum File { Loading, Ready, Unreadable }

#[derive(Debug, Clone, Default)]
struct Eye { uid: Option<String>, texts: Vec<String>, table: u64, icon: String }

/// What the server says about one annotation of a JT file.
#[derive(Debug, Clone, Default, PartialEq)]
struct Characteristic {
    /// The name of each characteristic, such as `PC186`.
    names: Vec<String>,
    /// The names of the characteristics and of their parts.
    labels: HashSet<String>,
    /// Ids that the page's own objects for them carry.
    ids: HashSet<String>,
}

#[derive(Default)]
struct Names { by_name: HashMap<String, Vec<String>>, by_uid: HashMap<String, String> }

#[derive(Default)]
pub struct Agent {
    map: NetworkMap,
    names: Option<Names>,
    tickets: HashMap<String, String>,
    files: HashMap<String, File>,
    /// Files switched on by an eye, in the order they were asked for.
    batch: Vec<String>,
    open_lines: HashSet<String>,
    selected: Vec<String>,
    /// By annotation id.
    characteristics: HashMap<String, Characteristic>,
    selected_annotations: HashSet<String>,
    /// The last state of each characteristic's own eye, by the id of the page's object.
    characteristic_eyes: HashMap<String, bool>,
    /// The user has used one of those eyes, so they decide; until then annotations come with their part.
    characteristic_eyes_used: bool,
    eyes: Vec<Eye>,
    eye_seen: HashMap<String, String>,
    /// Eyes clicked a moment ago, with the icon that the page still shows for them.
    clicked: HashMap<String, String>,
    /// Half-open eyes clicked a moment ago.
    half_open: HashSet<String>,
    /// Whether this page's rows do name lines that the map knows.
    exact: bool,
    /// The user chose the Default Viewer; only their own action brings Nexus back.
    dismissed: bool,
    page: Option<String>,
}

fn texts(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_owned)).collect() }

fn percent_decode(text: &str) -> Option<String> {
    let raw = text.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(raw.len()), 0);
    while i < raw.len() {
        let hex = (raw[i] == b'%').then(|| raw.get(i + 1..i + 3)).flatten()
            .and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(raw[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).ok()
}

/// The plain file name in a file's key.
pub fn file_name(key: &str) -> String {
    percent_decode(key).unwrap_or_else(|| key.to_owned()).rsplit(['\\', '/']).next().unwrap_or_default().to_owned()
}

pub fn url_encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Every ticket for a JT file in a response, including those inside JSON kept as text.
fn tickets_in(v: &Value, out: &mut Vec<(String, String)>) {
    match v {
        Value::String(s) => {
            if let Some(key) = file_key(s) { return out.push((key.to_owned(), s.clone())); }
            if s.trim_start().starts_with(['{', '[']) {
                if let Ok(inner) = serde_json::from_str::<Value>(s) { tickets_in(&inner, out); }
            } else if s.contains('%') {
                if let Some(plain) = percent_decode(s) {
                    if let Some(key) = file_key(&plain) { out.push((key.to_owned(), plain.clone())); }
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| tickets_in(x, out)),
        Value::Object(o) => o.values().for_each(|x| tickets_in(x, out)),
        _ => {}
    }
}

/// Reads the parallel lists of annotation ids and their characteristics, wherever they are in a response.
fn characteristics_in(v: &Value, out: &mut HashMap<String, Characteristic>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| characteristics_in(x, out)),
        Value::Object(o) => {
            let list = |name| o.get(name).and_then(Value::as_array);
            for (i, id) in list("PMI_UUID_Key").into_iter().flatten().enumerate() {
                let Some(id) = id.as_str().filter(|id| !id.is_empty()) else { continue };
                let c = out.entry(id.to_owned()).or_default();
                let entries = match list("PMI_characteristic_Key").and_then(|l| l.get(i)) {
                    Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
                    other => other.cloned().unwrap_or_default(),
                };
                for entry in entries.as_array().into_iter().flatten() {
                    let labels = texts(&entry["label"]);
                    if let Some(name) = labels.first().filter(|n| !c.names.contains(n)) { c.names.push(name.clone()); }
                    c.labels.extend(labels);
                    c.ids.extend(texts(&entry["ids"]).iter().flat_map(|i| i.split('/')).filter(|i| i.len() >= 8).map(str::to_owned));
                }
            }
            o.values().for_each(|x| characteristics_in(x, out));
        }
        _ => {}
    }
}

impl Characteristic {
    fn is(&self, uid: &str) -> bool { self.ids.iter().any(|id| uid.contains(id.as_str())) }
}

impl Agent {
    /// The graphics card was emptied: fetch what the picture needs, forget what `lost` names.
    pub fn fetch_again(&mut self, lost: impl Fn(&str) -> bool) -> Vec<Do> {
        self.files.retain(|key, state| *state != File::Ready || !lost(key));
        self.show(self.batch.clone())
    }
    pub fn response(&mut self, body: &str) -> Vec<Do> {
        const MARKS: [&str; 8] = ["PMI_UUID_Key", ".jt", ".JT", "childrenInfo", "additionalPropertiesMap2", "saveEvents", "bl_parent", "\"deleted\""];
        if !MARKS.iter().chain(&["%2ejt", "awb0Parent", "fnd0RelativeTransform"]).any(|m| body.contains(m)) { return vec![]; }
        let Ok(v) = serde_json::from_str::<Value>(body) else { return vec![] };
        let mut found = Vec::new();
        tickets_in(&v, &mut found);
        let mut out = Vec::new();
        for (key, ticket) in found {
            self.tickets.insert(key.clone(), ticket.clone());
            if self.files.contains_key(&key) { continue; }
            let wanted = self.batch.contains(&key);
            self.files.insert(key.clone(), File::Loading);
            out.push(Do::Download { key, ticket, wanted });
        }
        let mut characteristics = self.characteristics.clone();
        characteristics_in(&v, &mut characteristics);
        if characteristics != self.characteristics { self.characteristics = characteristics; out.push(Do::Draw); }
        if self.map.learn(&v) {
            self.names = None;
            // Parts that have just arrived, or were moved or consumed, under a line whose eye is open.
            let open: Vec<String> = self.open_lines.iter().cloned().collect();
            let joined: Vec<String> = self.map.files_under(&open).into_iter().filter(|k| !self.batch.contains(k)).collect();
            out.extend(self.show(joined));
            out.extend(self.sync_eyes());
        }
        out
    }

    fn names(&mut self) -> &Names {
        self.names.get_or_insert_with(|| {
            let mut n = Names::default();
            for (uid, name) in self.map.names() {
                n.by_uid.insert(uid.to_owned(), name.to_owned());
                n.by_name.entry(name.to_owned()).or_default().push(uid.to_owned());
            }
            n
        })
    }

    fn known(&mut self, uid: &Option<String>) -> Option<String> {
        uid.clone().filter(|u| self.names().by_uid.contains_key(u))
    }

    fn named(&mut self, texts: &[String]) -> Option<(String, Vec<String>)> {
        let names = self.names();
        texts.iter().find_map(|t| names.by_name.get(t).map(|uids| (t.clone(), uids.clone())))
    }

    /// The page's report: which object it shows and every eye icon on screen.
    pub fn page_report(&mut self, report: &Value) -> Vec<Do> {
        let mut out = Vec::new();
        let page = report["page"].as_str().unwrap_or_default().to_owned();
        if self.page.as_ref().is_some_and(|p| *p != page) {
            // What was hidden belongs to the page; the structure learned so far stays useful.
            self.map.show_all();
            self.batch.clear();
            self.open_lines.clear();
            self.selected.clear();
            self.selected_annotations.clear();
            self.characteristic_eyes.clear();
            self.characteristic_eyes_used = false;
            self.eye_seen.clear();
            self.clicked.clear();
            self.half_open.clear();
            self.dismissed = false;
            out.push(Do::Draw);
        }
        self.page = Some(page);
        self.eyes = report["eyes"].as_array().into_iter().flatten().map(|e| Eye {
            uid: e["u"].as_str().map(str::to_owned), texts: texts(&e["t"]),
            table: e["b"].as_u64().unwrap_or(0), icon: e["i"].as_str().unwrap_or_default().to_owned(),
        }).collect();
        for eye in &self.eyes {
            let Some(uid) = eye.uid.as_ref().filter(|u| self.characteristics.values().any(|c| c.is(u))) else { continue };
            let open = eye.icon != "indicatorHidden";
            if self.characteristic_eyes.insert(uid.clone(), open).unwrap_or(false) == open { continue; }
            self.characteristic_eyes_used = true;
            out.push(Do::Draw);
        }
        out.extend(self.sync_eyes());
        out
    }

    /// Acts on a click at once; the page changes the icon only after its own viewer is done.
    pub fn eye_clicked(&mut self, eye: &Value) -> Vec<Do> {
        let Some(line) = self.known(&eye["u"].as_str().map(str::to_owned)) else { return vec![] };
        let icon = eye["i"].as_str().unwrap_or_default();
        let next = match icon {
            "indicatorShown" => "indicatorHidden",
            "indicatorHidden" => "indicatorShown",
            // As in the Default Viewer: shows what is missing, or hides all if nothing is.
            "indicatorPartiallyShown" => {
                self.half_open.insert(line.clone());
                if self.map.states_under(&line).0 { "indicatorShown" } else { "indicatorHidden" }
            }
            _ => return vec![],
        };
        // Clicked again before the page has caught up: leave it to the icon.
        if self.clicked.remove(&line).is_some() { return vec![]; }
        self.clicked.insert(line.clone(), icon.to_owned());
        self.eye_seen.insert(line.clone(), next.to_owned());
        self.set_lines(vec![line], next == "indicatorShown")
    }

    /// The page has had its time. An icon that has not changed by now means that it refused the click.
    pub fn clicks_over(&mut self) -> Vec<Do> {
        self.clicked.clear();
        let mut out = self.sync_eyes();
        for line in std::mem::take(&mut self.half_open) {
            // The page still shows something below this line, but Nexus nothing.
            let half = self.eyes.iter().any(|e| e.uid.as_ref() == Some(&line) && e.icon == "indicatorPartiallyShown");
            if half && !self.map.states_under(&line).1 { out.extend(self.set_lines(vec![line], true)); }
        }
        out
    }

    /// The page's own eye icons are the source of truth; act on those that changed.
    fn sync_eyes(&mut self) -> Vec<Do> {
        let mut order = Vec::new();
        let mut found: HashMap<String, (String, Vec<String>)> = HashMap::new();
        for eye in self.eyes.clone() {
            let (id, uids) = if let Some(line) = self.known(&eye.uid) {
                self.exact = true;
                (line.clone(), vec![line])
            } else if self.exact && eye.uid.is_some() {
                // Not heard of yet, or just removed. Going by name could reach the same part in the other tree.
                continue;
            } else if let Some((name, uids)) = self.named(&eye.texts) {
                (format!("{} {name}", eye.table), uids)
            } else { continue };
            if !found.contains_key(&id) { order.push(id.clone()); } else if eye.icon != "indicatorShown" { continue; }
            found.insert(id, (eye.icon, uids));
        }
        let mut changes = Vec::new();
        for id in order {
            let (icon, uids) = found.remove(&id).unwrap_or_default();
            if self.clicked.get(&id) == Some(&icon) { continue; }
            self.clicked.remove(&id);
            if self.eye_seen.get(&id) == Some(&icon) { continue; }
            if icon != "indicatorPartiallyShown" { changes.push((icon == "indicatorShown", uids)); }
            self.eye_seen.insert(id, icon);
        }
        // Where two trees disagree about a part, the open eye wins.
        changes.sort_by_key(|(visible, _)| *visible);
        changes.into_iter().flat_map(|(visible, uids)| self.set_lines(uids, visible)).collect()
    }

    fn set_lines(&mut self, uids: Vec<String>, visible: bool) -> Vec<Do> {
        let keys = self.map.set_visible(&uids, visible);
        for uid in uids { if visible { self.open_lines.insert(uid); } else { self.open_lines.remove(&uid); } }
        if !visible { return vec![Do::Draw]; }
        self.dismissed = false;
        self.show(keys)
    }

    fn show(&mut self, keys: Vec<String>) -> Vec<Do> {
        let mut out = Vec::new();
        for key in keys {
            if !self.batch.contains(&key) { self.batch.push(key.clone()); }
            match self.files.get(&key) {
                Some(File::Ready | File::Unreadable) => {}
                // Already on its way, perhaps behind files nobody has asked for.
                Some(File::Loading) | None => if let Some(ticket) = self.tickets.get(&key).cloned() {
                    self.files.insert(key.clone(), File::Loading);
                    out.push(Do::Download { key, ticket, wanted: true });
                },
            }
        }
        out.push(Do::Draw);
        out
    }

    pub fn file_ready(&mut self, key: &str, shapeless: bool) -> Vec<Do> {
        self.files.insert(key.to_owned(), File::Ready);
        // Assembly files hold structure only; their parts carry the shapes.
        if shapeless { self.map.mark_shapeless(key); }
        vec![Do::Draw]
    }

    /// The file has a format the decoder does not read, so trying again is pointless.
    pub fn file_unreadable(&mut self, key: &str) { self.files.insert(key.to_owned(), File::Unreadable); }

    /// The file did not arrive, or its meshes were let go; the next mention or eye fetches it again.
    pub fn file_missing(&mut self, key: &str) { self.files.remove(key); }

    pub fn dismissed(&self) -> bool { self.dismissed }

    /// Files that belong in the picture, hidden or not.
    pub fn drawn(&self) -> Vec<String> {
        if self.dismissed { return vec![]; }
        let ready = |k: &&String| self.files.get(*k) == Some(&File::Ready);
        self.batch.iter().filter(ready).cloned().collect()
    }

    /// The same files at each of their places.
    pub fn placed(&mut self) -> Vec<Placed> {
        let selected = self.map.places_under(&self.selected);
        let mut out = Vec::new();
        for file in self.drawn() {
            for (place, mut at, hidden) in self.map.places(&file) {
                // The server measures in metres.
                for v in &mut at[12..15] { *v *= 1000.0; }
                let spot = (file.clone(), place);
                out.push(Placed { highlighted: selected.contains(&spot), file: spot.0, place, at: at.map(|v| v as f32), hidden });
            }
        }
        out
    }

    /// How many files with an open eye are still on their way, and how many cannot be read.
    pub fn waiting(&mut self) -> (usize, usize) {
        let hidden = self.hidden();
        let count = |state| self.batch.iter().filter(|k| !hidden.contains(*k) && self.files.get(*k) == Some(&state)).count();
        (count(File::Loading), count(File::Unreadable))
    }

    pub fn hidden(&mut self) -> HashSet<String> {
        self.map.hidden_files().into_iter().collect()
    }

    /// Files and annotations.
    pub fn highlighted(&mut self) -> HashSet<String> {
        self.map.files_under(&self.selected).into_iter().chain(self.selected_annotations.iter().cloned()).collect()
    }

    /// Annotations to show. Those in a file that the server does not list, such as of older revisions, are left out.
    pub fn annotations(&self) -> HashSet<String> {
        let open: Vec<&String> = self.characteristic_eyes.iter().filter(|(_, open)| **open).map(|(uid, _)| uid).collect();
        self.characteristics.iter().filter(|(_, c)| !self.characteristic_eyes_used || open.iter().any(|u| c.is(u))).map(|(id, _)| id.clone()).collect()
    }

    /// The names of an annotation's characteristics.
    pub fn label(&self, annotation: &str) -> String { self.characteristics.get(annotation).map(|c| c.names.join(", ")).unwrap_or_default() }

    /// Switches between the Nexus view and the Default Viewer. Without any open eye, Nexus shows all it has.
    pub fn toggle_view(&mut self) -> Vec<Do> {
        if !self.drawn().is_empty() { self.dismissed = true; return vec![Do::Draw]; }
        self.dismissed = false;
        if self.batch.is_empty() {
            self.batch = self.tickets.keys().filter(|k| self.files.get(*k) == Some(&File::Ready)).cloned().collect();
            self.batch.sort();
            self.map.open_all();
        }
        vec![Do::Draw]
    }

    /// A click on a line's row highlights its parts, one on a characteristic its annotation.
    pub fn row_clicked(&mut self, row: &Value) -> Vec<Do> {
        let line = self.known(&row["u"].as_str().map(str::to_owned));
        if line.is_none() {
            let (uid, words) = (row["u"].as_str().unwrap_or_default(), texts(&row["t"]));
            let find = |test: &dyn Fn(&Characteristic) -> bool| -> HashSet<String> {
                self.characteristics.iter().filter(|(_, c)| test(c)).map(|(id, _)| id.clone()).collect()
            };
            let mut found = find(&|c| c.is(uid));
            if found.is_empty() { found = find(&|c| words.iter().any(|w| c.labels.contains(w))); }
            if !found.is_empty() {
                self.selected.clear();
                self.selected_annotations = found;
                return vec![Do::Draw];
            }
        }
        let lines = match line { Some(l) => vec![l], None => self.named(&texts(&row["t"])).map(|(_, u)| u).unwrap_or_default() };
        if lines.is_empty() { return vec![]; }
        self.selected = lines;
        self.selected_annotations.clear();
        vec![Do::Draw]
    }

    /// A click in the picture; `None` is a click beside the parts.
    pub fn part_clicked(&mut self, part: Option<(&str, usize)>) -> Vec<Do> {
        self.selected_annotations.clear();
        self.selected = part.map(|(file, place)| self.map.lines_at(file, place)).unwrap_or_default();
        let mut out = vec![Do::Draw];
        if !self.selected.is_empty() {
            let selected = self.selected.clone();
            let names = self.names();
            out.push(Do::SelectRows(selected.iter().map(|u| json!({ "u": u, "n": names.by_uid.get(u) })).collect()));
        }
        out
    }

    pub fn annotation_clicked(&mut self, id: &str) -> Vec<Do> {
        self.selected.clear();
        self.selected_annotations = [id.to_owned()].into();
        let rows: Vec<Value> = self.characteristics.get(id).into_iter().flat_map(|c| c.names.iter().map(|n| json!({ "u": id, "n": n, "ids": c.ids }))).collect();
        if rows.is_empty() { vec![Do::Draw] } else { vec![Do::Draw, Do::SelectRows(rows.into())] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(id: &str) -> String { format!("SR::N::BOMLine,,2,{id},CC,PRODUCT.OCC.1...") }
    fn process(id: &str) -> String { format!("SR::N::Mfg0BvrOperation,,2,{id},CC,PROCESS.OCC.1...") }
    fn ticket(file: &str) -> String { format!("{}T17%3b%5cvol%5c{file}.jt", "ab12".repeat(16)) }
    fn key(file: &str) -> String { format!("%5cvol%5c{file}.jt") }

    fn structure(lines: &[(String, &str, &str, Option<&str>)]) -> String {
        let objects: serde_json::Map<_, _> = lines.iter().map(|(uid, parent, name, _)| (uid.clone(), json!({ "props": {
            "bl_line_name": { "uiValues": [name] }, "bl_parent": { "dbValues": [parent] }, "bl_revision": { "dbValues": [name] } } }))).collect();
        let files: serde_json::Map<_, _> = lines.iter().filter_map(|(uid, _, _, f)| Some((uid.clone(), json!({
            "additionalPropertiesMap2": { "JTFileTicket": [ticket((*f)?)] } })))).collect();
        json!({ "ServiceData": { "modelObjects": objects }, "relatedObjectsMap": files }).to_string()
    }
    fn eye(uid: &str, open: bool) -> Value { json!({ "u": uid, "i": if open { "indicatorShown" } else { "indicatorHidden" } }) }
    fn eyes(list: &[Value]) -> Value { json!({ "page": "p", "eyes": list }) }
    fn visible(a: &mut Agent) -> Vec<String> { let h = a.hidden(); a.drawn().into_iter().filter(|k| !h.contains(k)).collect() }
    fn downloads(d: &[Do]) -> Vec<(&str, bool)> {
        d.iter().filter_map(|d| match d { Do::Download { key, wanted, .. } => Some((key.as_str(), *wanted)), _ => None }).collect()
    }

    /// Two parts under an engine, also consumed by an operation; both files have arrived.
    fn loaded() -> Agent {
        let (top, op) = (product("engine"), process("op"));
        let mut a = Agent::default();
        let d = a.response(&structure(&[(top.clone(), "", "Engine", None), (product("piston"), &top, "Piston", Some("piston")),
            (product("ring"), &top, "Ring", Some("ring")), (op.clone(), "", "Fit", None), (process("used"), &op, "Piston", None)]));
        let mut d = downloads(&d); d.sort();
        assert_eq!(d, [(key("piston").as_str(), false), (key("ring").as_str(), false)]);
        for f in ["piston", "ring"] { a.file_ready(&key(f), false); }
        a
    }

    #[test] fn eyes_draw_and_hide_without_a_second_download() {
        let mut a = loaded();
        assert!(a.drawn().is_empty(), "nothing is drawn before an eye is opened");
        for (open, expected) in [(true, vec![key("piston"), key("ring")]), (false, vec![]), (true, vec![key("piston"), key("ring")])] {
            let d = a.page_report(&eyes(&[eye(&product("engine"), open)]));
            assert!(downloads(&d).is_empty());
            assert_eq!(visible(&mut a), expected);
        }
        // The other tree shows the same part.
        a.page_report(&eyes(&[eye(&process("used"), false)]));
        assert_eq!(visible(&mut a), [key("ring")]);
    }

    #[test] fn click_acts_at_once_and_the_icon_has_the_last_word() {
        let mut a = loaded();
        let (engine, ring) = (product("engine"), product("ring"));
        a.page_report(&eyes(&[eye(&engine, false), eye(&ring, false)]));
        a.eye_clicked(&eye(&engine, false));
        assert_eq!(visible(&mut a).len(), 2);
        a.page_report(&eyes(&[eye(&engine, false), eye(&ring, true)]));
        assert_eq!(visible(&mut a).len(), 2, "an icon that is late does not undo the click");
        a.page_report(&eyes(&[eye(&engine, true), eye(&ring, true)]));
        a.eye_clicked(&eye(&ring, true));
        assert_eq!(visible(&mut a), [key("piston")]);
        a.clicks_over();
        assert_eq!(visible(&mut a).len(), 2, "the page refused");
    }

    #[test] fn half_open_eye_shows_what_is_missing_or_hides_all_at_once() {
        let mut a = loaded();
        let (engine, ring) = (product("engine"), product("ring"));
        let half = json!({ "u": engine, "i": "indicatorPartiallyShown" });
        a.page_report(&eyes(&[half.clone(), eye(&ring, true)]));
        a.eye_clicked(&half);
        assert_eq!(visible(&mut a).len(), 2, "the piston was missing");
        a.page_report(&eyes(&[half.clone(), eye(&ring, true)]));
        a.clicks_over();
        assert_eq!(visible(&mut a).len(), 2, "a line without a JT keeps the eye half open");
        a.eye_clicked(&half);
        assert!(visible(&mut a).is_empty());
        a.page_report(&eyes(&[eye(&engine, false), eye(&ring, false)]));
        a.clicks_over();
        assert!(visible(&mut a).is_empty());

        a.page_report(&eyes(&[half.clone(), eye(&ring, true)]));
        a.eye_clicked(&eye(&product("piston"), false));
        a.eye_clicked(&half);
        assert!(visible(&mut a).is_empty());
        a.clicks_over();
        assert_eq!(visible(&mut a).len(), 2, "the page refused");
    }

    #[test] fn part_moved_under_an_open_eye_is_drawn_and_one_never_heard_of_is_not_guessed() {
        let mut a = loaded();
        a.page_report(&eyes(&[eye(&product("engine"), true)]));
        let d = a.response(&structure(&[(product("bolt"), &product("engine"), "Bolt", Some("bolt"))]));
        assert!(downloads(&d).contains(&(key("bolt").as_str(), true)), "an open eye makes it urgent");
        a.file_ready(&key("bolt"), false);
        assert!(visible(&mut a).contains(&key("bolt")));
        a.page_report(&eyes(&[json!({ "u": "unknown", "t": ["Ring"], "i": "indicatorHidden" })]));
        assert!(visible(&mut a).contains(&key("ring")));
    }

    #[test] fn rows_without_ids_are_found_by_name() {
        let mut a = loaded();
        a.page_report(&eyes(&[json!({ "t": ["", "Ring"], "b": 1, "i": "indicatorShown" })]));
        assert_eq!(visible(&mut a), [key("ring")]);
    }

    #[test] fn selection_goes_both_ways() {
        let mut a = loaded();
        a.row_clicked(&json!({ "u": process("used") }));
        assert_eq!(a.highlighted(), [key("piston")].into());
        let Some(Do::SelectRows(rows)) = a.part_clicked(Some((&key("piston"), 0))).pop() else { panic!("rows are selected") };
        let mut uids: Vec<_> = rows.as_array().unwrap().iter().map(|r| r["u"].as_str().unwrap().to_owned()).collect();
        uids.sort();
        assert_eq!(uids, [product("piston"), process("used")]);
        a.part_clicked(None);
        assert!(a.highlighted().is_empty());
    }

    #[test] fn one_file_at_several_places_is_shown_hidden_and_selected_one_by_one() {
        let top = product("wing");
        let mut a = Agent::default();
        a.response(&structure(&[(top.clone(), "", "Wing", None), (product("left"), &top, "Bolt", Some("bolt")), (product("right"), &top, "Bolt", Some("bolt"))]));
        a.file_ready(&key("bolt"), false);
        let place = |id: &str, t: &str| (product(id), json!({ "props": { "fnd0RelativeTransform": { "dbValues": [t] } } }));
        let objects: serde_json::Map<_, _> = [place("left", "3 1 0 0"), place("right", "12 2 0 0 0 1 0 0 0 1 1 0 0")].into_iter().collect();
        a.response(&json!({ "ServiceData": { "modelObjects": objects } }).to_string());
        let at = |a: &mut Agent| a.placed().iter().filter(|p| !p.hidden).map(|p| p.at[12]).collect::<Vec<_>>();

        a.eye_clicked(&eye(&product("left"), false));
        assert_eq!(at(&mut a), [1000.0], "the other bolt was not asked for");
        a.eye_clicked(&eye(&product("right"), false));
        assert_eq!(at(&mut a), [1000.0, 2000.0]);
        assert_eq!(a.placed()[1].at[..12], [0., 0., 1., 0., 1., 0., 0., 0., 0., 1., 0., 0.], "turned as the rows say");
        a.clicks_over();
        a.eye_clicked(&eye(&product("left"), true));
        assert_eq!(at(&mut a), [2000.0]);
        let Some(Do::SelectRows(rows)) = a.part_clicked(Some((&key("bolt"), 1))).pop() else { panic!("rows are selected") };
        assert_eq!((rows.as_array().unwrap().len(), &rows[0]["u"]), (1, &json!(product("right"))));
        assert_eq!(a.placed().iter().map(|p| p.highlighted).collect::<Vec<_>>(), [false, true]);
    }

    #[test] fn characteristics_and_their_annotations_select_each_other() {
        let mut a = loaded();
        let (first, second) = ("11111111-aaaa", "22222222-bbbb");
        let entry = |label: &[&str], id: &str| json!({ "label": label, "ids": [format!("{id}-base/{id}-item")] });
        let d = a.response(&json!({ "relatedObjectsMap": { "line": { "additionalPropertiesMap2": {
            "PMI_UUID_Key": [first, second, "33333333-cccc"],
            "PMI_characteristic_Key": [json!([entry(&["PC1", "PC1a"], "alphaalpha")]).to_string(), json!([entry(&["PC2"], "betabeta"), entry(&["PC3"], "gammagamma")]).to_string()]
        } } } }).to_string());
        assert_eq!(d, [Do::Draw]);
        assert_eq!(a.annotations().len(), 3, "one without a characteristic is still an annotation of the part");
        assert_eq!((a.label(first), a.label(second)), ("PC1".to_owned(), "PC2, PC3".to_owned()));

        a.row_clicked(&json!({ "u": "SR::N::Chx0DimensionChx::::gammagamma-item-A" }));
        assert_eq!(a.highlighted(), [second.to_owned()].into());
        a.row_clicked(&json!({ "t": ["PC1a"] }));
        assert_eq!(a.highlighted(), [first.to_owned()].into());
        a.row_clicked(&json!({ "u": product("ring") }));
        assert_eq!(a.highlighted(), [key("ring")].into());
        let Some(Do::SelectRows(rows)) = a.annotation_clicked(second).pop() else { panic!("rows are selected") };
        assert_eq!([&rows[0]["n"], &rows[1]["n"]], ["PC2", "PC3"]);
        assert_eq!(a.highlighted(), [second.to_owned()].into());

        // The page's own eyes for characteristics decide from the first time one is used.
        let own = |id: &str, open| eye(&format!("SR::N::Chx0NoteChx::::{id}-item-A"), open);
        a.page_report(&eyes(&[own("alphaalpha", false), own("betabeta", false), own("gammagamma", false)]));
        assert_eq!(a.annotations().len(), 3, "closed eyes that nobody has used hide nothing");
        a.page_report(&eyes(&[own("alphaalpha", false), own("betabeta", false), own("gammagamma", true)]));
        assert_eq!(a.annotations(), [second.to_owned()].into());
        a.page_report(&eyes(&[own("alphaalpha", true)]));
        assert_eq!(a.annotations().len(), 2, "a row that is scrolled away keeps its state");
        a.page_report(&eyes(&[own("alphaalpha", false), own("gammagamma", false)]));
        assert!(a.annotations().is_empty());
    }

    #[test] fn emptied_graphics_card_is_filled_again() {
        let mut a = loaded();
        a.page_report(&eyes(&[eye(&product("engine"), true)]));
        let d = a.fetch_again(|k| k == key("ring"));
        assert_eq!(downloads(&d), [(key("ring").as_str(), true)]);
        assert_eq!(a.drawn(), [key("piston")]);
    }

    #[test] fn addresses_are_encoded_once() {
        assert_eq!(file_name("%5cvol%5cA%20b.jt"), "A b.jt");
        assert_eq!(url_encode("a%5cb&c"), "a%255cb%26c");
    }
    #[test] fn default_viewer_stays_until_the_user_acts() {
        let mut a = loaded();
        a.page_report(&eyes(&[eye(&product("engine"), true)]));
        a.toggle_view();
        a.response(&structure(&[(product("bolt"), &product("engine"), "Bolt", Some("bolt"))]));
        assert!(a.drawn().is_empty());
        a.toggle_view();
        assert!(!a.drawn().is_empty());
    }

    #[test] fn failed_download_is_tried_again() {
        let mut a = loaded();
        a.file_missing(&key("ring"));
        let d = a.page_report(&eyes(&[eye(&product("ring"), true)]));
        assert_eq!(downloads(&d), [(key("ring").as_str(), true)]);
    }

    #[test] fn tickets_are_found_inside_text() {
        let mut found = Vec::new();
        tickets_in(&json!({ "a": json!({ "b": ticket("x") }).to_string(), "c": "not-a-ticket.jt" }), &mut found);
        assert_eq!(found, [(key("x"), ticket("x"))]);
    }
}
