//! Learns the open structure from responses. No requests, tickets, or credentials are kept here.
//!
//! Lines belong to a structure (product or process); a line can also refer to lines in another
//! structure. The map is kept up as edits arrive, so asking what to draw never needs a request.
#![forbid(unsafe_code)]

use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::Value;

const TREE_RELATIONS: [&str; 5] = ["Mfg0sub_elements", "Mfg0consumed_material", "Mfg0used_equipment", "Mfg0assigned_workarea", "elb0processOperations"];

#[derive(Debug, Clone, Default)]
struct Line {
    seq: u64,
    parent: Option<String>,
    name: Option<String>,
    revision: Option<String>,
    files: Vec<String>,
    same: BTreeSet<String>,
    uses: BTreeSet<String>,
    place: Option<Matrix>,
    hidden: bool,
    opened: bool,
}

/// Column-major, in metres.
pub type Matrix = [f64; 16];
pub const IDENTITY: Matrix = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

fn matrix(text: &str) -> Option<Matrix> {
    let numbers: Vec<f64> = text.split_whitespace().map(|n| n.parse().ok().filter(|n: &f64| n.is_finite())).collect::<Option<_>>()?;
    let (&count, values) = numbers.split_first()?;
    if ![0.0, 3.0, 12.0].contains(&count) || values.len() != count as usize { return None; }
    let mut m = IDENTITY;
    for (i, v) in values.iter().enumerate() { if i < 3 { m[12 + i] = *v } else { m[(i - 3) % 3 * 4 + (i - 3) / 3] = *v } }
    Some(m)
}
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum())
}

#[derive(Debug)]
struct Group { at: Matrix, own: Vec<String>, linked: Vec<String> }
impl Group { fn lines(&self) -> impl Iterator<Item = &String> { self.own.iter().chain(&self.linked) } }

#[derive(Debug, Default)]
struct Index {
    children: HashMap<String, Vec<String>>,
    files: HashMap<String, Vec<String>>,
    owners: HashMap<String, Vec<String>>,
    groups: HashMap<String, Vec<Group>>,
    spots: HashMap<String, Vec<(String, usize)>>,
}
impl Index {
    fn lines_at(&self, uid: &str) -> impl Iterator<Item = &String> {
        self.spots.get(uid).into_iter().flatten().flat_map(|(f, i)| self.groups[f][*i].lines())
    }
}

#[derive(Debug, Default)]
pub struct NetworkMap {
    lines: HashMap<String, Line>,
    seq: u64,
    index: Option<Index>,
    removed: HashMap<String, (String, Line)>,
    seen_files: HashSet<String>,
    shapeless: HashSet<String>,
}

/// The stable part of a file ticket. The signed prefix is deliberately not retained.
pub fn file_key(ticket: &str) -> Option<&str> {
    if ticket.len() < 36 || !ticket.as_bytes().iter().take(32).all(u8::is_ascii_hexdigit) { return None; }
    let start = ticket.find('\\').or_else(|| ticket.find("%5c")).or_else(|| ticket.find("%5C"))?;
    let path = &ticket[start..];
    if !path.is_ascii() || !path.to_ascii_lowercase().ends_with(".jt") || path.contains(char::is_control) { return None; }
    Some(path)
}

fn window(uid: &str) -> Option<&str> { uid.split('.').filter(|s| !s.is_empty()).nth(4) }
fn same_structure(a: &str, b: &str) -> bool {
    match (window(a), window(b)) { (Some(x), Some(y)) => x == y, _ => true }
}
fn strings(v: &Value) -> impl Iterator<Item = &str> { v.as_array().into_iter().flatten().filter_map(Value::as_str) }
fn members(v: &Value) -> impl Iterator<Item = (&String, &Value)> { v.as_object().into_iter().flatten() }
fn items(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }
fn filled(v: &Value) -> Option<String> { v.as_str().filter(|s| !s.is_empty()).map(str::to_owned) }

impl NetworkMap {
    /// Learns from one response body. Returns whether anything changed.
    pub fn read(&mut self, body: &str) -> bool {
        match serde_json::from_str(body) {
            Ok(v) => self.learn(&v),
            Err(e) => { eprintln!("network: invalid response JSON: {e}"); false }
        }
    }

    pub fn learn(&mut self, v: &Value) -> bool {
        const MARKS: [&str; 4] = ["ServiceData", "extraObjs", "relatedObjectsMap", "saveEvents"];
        match v {
            Value::Object(o) if MARKS.iter().any(|k| o.contains_key(*k)) => self.response(v),
            Value::Object(o) => o.values().fold(false, |any, x| self.learn(x) | any),
            Value::Array(a) => a.iter().fold(false, |any, x| self.learn(x) | any),
            _ => false,
        }
    }

    fn response(&mut self, r: &Value) -> bool {
        let first_new = self.seq;
        let mut changed = self.lines_in(r);
        changed |= self.save_events(&r["saveEvents"]);
        for uid in strings(&r["ServiceData"]["deleted"]) { changed |= self.remove(uid); }
        if changed { self.index = None; self.hide_new_lines(first_new); }
        changed
    }

    fn lines_in(&mut self, r: &Value) -> bool {
        let mut changed = false;
        for (uid, object) in members(&r["ServiceData"]["modelObjects"]) {
            let props = &object["props"];
            let first = |name: &str, side: &str| filled(&props[name][side][0]);
            let parent = if props["bl_parent"].is_object() { &props["bl_parent"] } else { &props["awb0Parent"] };
            let place = first("fnd0RelativeTransform", "dbValues").and_then(|t| matrix(&t));
            if !parent.is_object() && place.is_none() && !props["bl_line_name"].is_object() && !props["bl_revision"].is_object() { continue; }
            changed |= self.update(uid, |line| {
                line.place = place.or(line.place);
                if parent.is_object() { line.parent = filled(&parent["dbValues"][0]); }
                if let Some(name) = first("bl_line_name", "uiValues").or_else(|| line.name.clone()).or_else(|| first("object_string", "uiValues")) {
                    line.name = Some(name);
                }
                if let Some(revision) = first("bl_revision", "dbValues") { line.revision = Some(revision); }
            });
        }
        for entry in items(&r["extraObjs"]) {
            let owner = entry["parentInfo"]["bomLine"]["uid"].as_str();
            for (info, parent) in std::iter::once((&entry["parentInfo"], None)).chain(items(&entry["childrenInfo"]).map(|c| (c, owner))) {
                let Some(uid) = filled(&info["bomLine"]["uid"]) else { continue };
                let tickets = items(&info["relatedObjects"]).flat_map(|o| items(&o["namedRefList"])).filter_map(|f| f["fileTicket"].as_str());
                changed |= self.describe(&uid, parent, tickets);
            }
        }
        for (uid, related) in members(&r["relatedObjectsMap"]) {
            let p = &related["additionalPropertiesMap2"];
            let parent = filled(&p["parent"][0]);
            let tickets: Vec<_> = strings(&p["JTFileTicket"]).chain(strings(&p["JT_Ticket"])).collect();
            if parent.is_none() && tickets.is_empty() && !p["composites"].is_array() && !p["children"].is_array() { continue; }
            changed |= self.describe(uid, parent.as_deref(), tickets.into_iter());
            for other in strings(&p["composites"]).filter(|o| !o.is_empty() && o != uid) {
                changed |= self.update(uid, |line| { line.same.insert(other.to_owned()); });
                changed |= self.update(other, |line| { line.same.insert(uid.clone()); });
            }
            for child in strings(&p["children"]).filter(|c| !c.is_empty() && same_structure(c, uid)) {
                changed |= self.update(child, |line| line.parent = Some(uid.clone()));
            }
        }
        changed
    }

    fn describe<'a>(&mut self, uid: &str, parent: Option<&str>, tickets: impl Iterator<Item = &'a str>) -> bool {
        let mut files: Vec<String> = Vec::new();
        for key in tickets.filter_map(file_key) { if !files.iter().any(|f| f == key) { files.push(key.to_owned()); } }
        self.seen_files.extend(files.iter().cloned());
        self.update(uid, |line| {
            if let Some(p) = parent { line.parent = Some(p.to_owned()); }
            if !files.is_empty() { line.files = files; }
        })
    }

    fn save_events(&mut self, events: &Value) -> bool {
        let by_id: HashMap<&str, &Value> = items(events).filter_map(|e| Some((e["eventId"].as_str()?, e))).collect();
        let (mut added, mut removed) = (Vec::new(), Vec::new());
        for e in items(events).filter(|e| e["eventType"] == "modifyRelations") {
            let Some(owner) = e["eventObjectUid"].as_str() else { continue };
            if !strings(&e["eventData"]).any(|r| TREE_RELATIONS.contains(&r)) { continue; }
            for member in strings(&e["relatedEvents"]).filter_map(|id| by_id.get(id)) {
                let Some(uid) = filled(&member["eventObjectUid"]) else { continue };
                match member["eventType"].as_str() {
                    Some("addedToRelation" | "create") => added.push((owner, uid)),
                    Some("removedFromRelation" | "delete") => removed.push((owner, uid)),
                    _ => {}
                }
            }
        }
        let mut changed = false;
        for (owner, uid) in &added {
            changed |= self.restore(uid);
            changed |= if same_structure(owner, uid) { self.update(uid, |line| line.parent = Some((*owner).to_owned())) }
                else { self.update(owner, |line| { line.uses.insert(uid.clone()); }) };
        }
        for (owner, uid) in removed.iter().filter(|r| !added.contains(r)) {
            if let Some(line) = self.lines.get_mut(*owner) { changed |= line.uses.remove(uid); }
            if self.lines.get(uid).is_some_and(|l| l.parent.as_deref() == Some(*owner)) { changed |= self.remove(uid); }
        }
        for e in items(events).filter(|e| e["eventType"] == "delete") {
            if let Some(uid) = e["eventObjectUid"].as_str() { changed |= self.remove(uid); }
        }
        changed
    }

    fn update(&mut self, uid: &str, change: impl FnOnce(&mut Line)) -> bool {
        let known = self.lines.get(uid);
        let mut line = known.cloned().unwrap_or_else(|| Line { seq: self.seq, ..Line::default() });
        change(&mut line);
        if line.parent.as_deref() == Some(uid) { line.parent = None; }
        if let Some(old) = known {
            let same = old.parent == line.parent && old.name == line.name && old.revision == line.revision
                && old.files == line.files && old.same == line.same && old.uses == line.uses && old.place == line.place;
            if same { return false; }
        } else { self.seq += 1; }
        self.lines.insert(uid.to_owned(), line);
        self.index = None;
        true
    }

    fn remove(&mut self, uid: &str) -> bool {
        if !self.lines.contains_key(uid) { return false; }
        for id in self.subtree(uid) {
            let Some(line) = self.lines.remove(&id) else { continue };
            for other in &line.same { if let Some(l) = self.lines.get_mut(other) { l.same.remove(&id); } }
            self.removed.insert(id, (uid.to_owned(), line));
        }
        self.index = None;
        true
    }

    fn restore(&mut self, uid: &str) -> bool {
        if self.lines.contains_key(uid) { return false; }
        let mut ids: Vec<(u64, String)> = self.removed.iter().filter(|(_, (root, _))| root == uid).map(|(id, (_, l))| (l.seq, id.clone())).collect();
        ids.sort();
        let any = !ids.is_empty();
        for (_, id) in ids {
            let Some((_, line)) = self.removed.remove(&id) else { continue };
            if self.lines.contains_key(&id) { continue; }
            self.lines.insert(id, Line { seq: self.seq, hidden: false, ..line });
            self.seq += 1;
        }
        if any { self.index = None; }
        any
    }

    fn hide_new_lines(&mut self, first_new: u64) {
        let index = self.take_index();
        let is_new = |l: &Line| l.seq >= first_new;
        let hide: Vec<String> = self.lines.iter().filter(|(_, l)| is_new(l)).filter(|(uid, line)| {
            let mut above = line.parent.as_deref().and_then(|p| self.lines.get(p));
            for _ in 0..self.lines.len() {
                match above { Some(a) if is_new(a) => above = a.parent.as_deref().and_then(|p| self.lines.get(p)), _ => break }
            }
            if above.is_some_and(|a| !is_new(a) && a.hidden) { return true; }
            let mut known = index.lines_at(uid).filter(|o| !same_structure(o, uid))
                .filter_map(|o| self.lines.get(o)).filter(|l| !is_new(l)).peekable();
            known.peek().is_some() && known.all(|l| l.hidden)
        }).map(|(uid, _)| uid.clone()).collect();
        for uid in hide { if let Some(l) = self.lines.get_mut(&uid) { l.hidden = true; } }
        self.index = Some(index);
    }

    fn take_index(&mut self) -> Index { self.index.take().unwrap_or_else(|| self.build_index()) }

    fn build_index(&self) -> Index {
        let mut order: Vec<(&String, &Line)> = self.lines.iter().collect();
        order.sort_by_key(|(_, l)| l.seq);
        let mut index = Index::default();
        let mut of_revision: HashMap<&str, Vec<&String>> = HashMap::new();
        for (uid, line) in &order {
            if let Some(p) = &line.parent { index.children.entry(p.clone()).or_default().push((*uid).clone()); }
            if let Some(r) = line.revision.as_deref().filter(|_| !line.files.is_empty()) {
                let files = of_revision.entry(r).or_default();
                for f in &line.files { if !files.contains(&f) { files.push(f); } }
            }
        }
        for (uid, line) in order {
            let mut files: Vec<&String> = line.files.iter().collect();
            if files.is_empty() { files = line.same.iter().filter_map(|o| self.lines.get(o)).flat_map(|l| &l.files).collect(); }
            if files.is_empty() { files = line.revision.as_deref().and_then(|r| of_revision.get(r)).cloned().unwrap_or_default(); }
            let mut own: Vec<String> = Vec::new();
            for f in files { if !self.shapeless.contains(f) && !own.contains(f) { own.push(f.clone()); } }
            for f in &own { index.owners.entry(f.clone()).or_default().push(uid.clone()); }
            if !own.is_empty() { index.files.insert(uid.clone(), own); }
        }
        for (file, owners) in &index.owners {
            let groups = self.group(owners);
            for (i, group) in groups.iter().enumerate() {
                for uid in group.lines() { index.spots.entry(uid.clone()).or_default().push((file.clone(), i)); }
            }
            for uid in owners.iter().filter(|o| !groups.iter().any(|g| g.lines().any(|l| l == *o))) {
                index.spots.entry(uid.clone()).or_default().extend((0..groups.len()).map(|i| (file.clone(), i)));
            }
            index.groups.insert(file.clone(), groups);
        }
        index
    }

    fn group(&self, owners: &[String]) -> Vec<Group> {
        let close = |a: &Matrix, b: &Matrix| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        let (mut groups, mut others): (Vec<Group>, Vec<&String>) = (vec![], vec![]);
        for uid in owners {
            let Some(at) = self.place(uid) else { others.push(uid); continue };
            match groups.iter_mut().find(|g| close(&g.at, &at)) {
                Some(g) => g.own.push(uid.clone()),
                None => groups.push(Group { at, own: vec![uid.clone()], linked: vec![] }),
            }
        }
        if groups.is_empty() { return vec![Group { at: IDENTITY, own: owners.to_vec(), linked: vec![] }]; }
        let only = groups.len() == 1;
        for uid in others {
            let same = &self.lines[uid].same;
            for g in &mut groups { if only || g.own.iter().any(|o| same.contains(o)) { g.linked.push(uid.clone()); } }
        }
        groups
    }

    fn place(&self, uid: &str) -> Option<Matrix> {
        let (mut at, mut line, mut told) = (IDENTITY, self.lines.get(uid)?, false);
        for _ in 0..1000 {
            if let Some(place) = &line.place { at = multiply(place, &at); told = true; }
            match &line.parent {
                None => return told.then_some(at),
                Some(_) if line.place.is_none() => return None,
                Some(parent) => line = self.lines.get(parent)?,
            }
        }
        None
    }

    fn with_index<T>(&mut self, f: impl FnOnce(&Self, &Index) -> T) -> T {
        let index = self.take_index();
        let out = f(self, &index);
        self.index = Some(index);
        out
    }

    pub fn subtree(&mut self, uid: &str) -> Vec<String> { self.with_index(|map, index| map.walk(index, [uid])) }

    fn walk<'a>(&self, index: &Index, from: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        let mut next: Vec<String> = from.into_iter().filter(|u| self.lines.contains_key(*u)).map(str::to_owned).collect();
        next.reverse();
        while let Some(id) = next.pop() {
            if !seen.insert(id.clone()) { continue; }
            next.extend(index.children.get(&id).into_iter().flatten().rev().cloned());
            out.push(id);
        }
        out
    }

    pub fn files_under(&mut self, uids: &[String]) -> Vec<String> {
        self.with_index(|map, index| {
            let mut seen = HashSet::new();
            map.walk(index, uids.iter().map(String::as_str)).iter()
                .flat_map(|uid| std::iter::once(uid).chain(&map.lines[uid].uses))
                .flat_map(|uid| index.files.get(uid).into_iter().flatten())
                .filter(|f| seen.insert((*f).clone())).cloned().collect()
        })
    }

    pub fn states_under(&mut self, uid: &str) -> (bool, bool) {
        self.with_index(|map, index| {
            let mut states = (false, false);
            for line in map.walk(index, [uid]) {
                let has_file = std::iter::once(&line).chain(&map.lines[&line].uses)
                    .flat_map(|u| index.files.get(u).into_iter().flatten()).any(|f| !map.shapeless.contains(f));
                if !has_file { continue; }
                if map.lines[&line].hidden || !map.opened(&line) { states.0 = true; } else { states.1 = true; }
            }
            states
        })
    }

    pub fn lines_of(&mut self, file: &str) -> Vec<String> {
        self.with_index(|_, index| index.owners.get(file).cloned().unwrap_or_default())
    }
    pub fn set_visible(&mut self, uids: &[String], visible: bool) -> Vec<String> {
        let files = self.files_under(uids);
        let lines = self.with_index(|map, index| {
            let below = map.walk(index, uids.iter().map(String::as_str));
            let others = below.iter().flat_map(|uid| std::iter::once(uid).chain(&map.lines[uid].uses)).flat_map(|uid| index.lines_at(uid));
            map.walk(index, uids.iter().chain(others).map(String::as_str))
        });
        for uid in lines { if let Some(l) = self.lines.get_mut(&uid) { l.hidden = !visible; l.opened |= visible; } }
        files
    }
    pub fn places(&mut self, file: &str) -> Vec<(usize, Matrix, bool)> {
        self.with_index(|map, index| {
            let Some(groups) = index.groups.get(file) else {
                let free = !map.seen_files.contains(file) && !map.shapeless.contains(file);
                return free.then_some((0, IDENTITY, false)).into_iter().collect();
            };
            groups.iter().enumerate().filter(|(_, g)| g.lines().any(|l| map.opened(l)))
                .map(|(i, g)| (i, g.at, g.own.iter().all(|l| map.lines[l].hidden))).collect()
        })
    }
    fn opened(&self, uid: &str) -> bool {
        let mut next = self.lines.get(uid);
        for _ in 0..1000 {
            let Some(line) = next else { return false };
            if line.opened { return true; }
            next = line.parent.as_ref().and_then(|p| self.lines.get(p));
        }
        false
    }
    pub fn places_under(&mut self, uids: &[String]) -> HashSet<(String, usize)> {
        self.with_index(|map, index| {
            map.walk(index, uids.iter().map(String::as_str)).iter()
                .flat_map(|uid| std::iter::once(uid).chain(&map.lines[uid].uses))
                .flat_map(|uid| index.spots.get(uid).into_iter().flatten()).cloned().collect()
        })
    }
    pub fn lines_at(&mut self, file: &str, place: usize) -> Vec<String> {
        self.with_index(|_, index| index.groups.get(file).and_then(|g| g.get(place)).into_iter().flat_map(Group::lines).cloned().collect())
    }
    pub fn hidden_files(&mut self) -> Vec<String> {
        self.with_index(|map, index| {
            let mut out: Vec<String> = map.seen_files.iter().filter(|f| !map.shapeless.contains(*f))
                .filter(|f| index.owners.get(*f).is_none_or(|o| o.iter().all(|uid| map.lines[uid].hidden))).cloned().collect();
            out.sort();
            out
        })
    }
    pub fn mark_shapeless(&mut self, file: &str) {
        if self.shapeless.insert(file.to_owned()) { self.index = None; }
    }
    pub fn show_all(&mut self) { self.lines.values_mut().for_each(|l| { l.hidden = false; l.opened = false; }); }
    pub fn open_all(&mut self) { self.lines.values_mut().for_each(|l| l.opened = true); }
    pub fn names(&self) -> Vec<(&str, &str)> {
        let mut all: Vec<_> = self.lines.iter().filter_map(|(uid, l)| Some((l.seq, uid.as_str(), l.name.as_deref()?))).collect();
        all.sort();
        all.into_iter().map(|(_, uid, name)| (uid, name)).collect()
    }
    pub fn parent_of(&self, uid: &str) -> Option<&str> { self.lines.get(uid)?.parent.as_deref() }
    pub fn len(&self) -> usize { self.lines.len() }
    pub fn is_empty(&self) -> bool { self.lines.is_empty() }
}
