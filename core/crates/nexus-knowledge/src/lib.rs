//! What the rendering agent remembers about JT files it has already seen.
//!
//! Meshes are saved exactly as decoded, so a file seen before is read back instead of decoded.
//! Two ways to recognise a file:
//! * by content: always safe, but the file must have been downloaded;
//! * by server path: skips the download too, but is only correct if a revised part gets a new
//!   path. It stays off until [`Options::trust_paths`] is set.
//!
//! Callers must only use a saved copy for a user to whom the server has just issued a ticket for
//! that file, and must keep one store per user. Tickets are never written to disk.

#![forbid(unsafe_code)]

mod saved;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{fs, io};

use nexus_jt::{DecodeError, Model};
pub use saved::{decode as decode_saved, encode as encode_saved, fingerprint};

const INDEX: &str = "knowledge.tsv";

#[derive(Debug, Clone)]
pub struct Options {
    /// Least recently used copies are deleted above this size.
    pub max_bytes: u64,
    /// Files that decode faster than this are not saved; reading them back would gain nothing.
    pub min_decode: Duration,
    /// Allow [`Store::load_by_path`]. See the crate documentation before enabling.
    pub trust_paths: bool,
}
impl Default for Options {
    fn default() -> Self { Self { max_bytes: 2 << 30, min_decode: Duration::from_millis(2), trust_paths: false } }
}

/// What was measured for one file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Profile {
    pub last_used_ms: u64,
    pub uses: u64,
    pub saved_bytes: u64,
    pub triangles: u64,
    pub decode_us: u64,
    /// Most recent time to read the saved copy; zero until first reused.
    pub load_us: u64,
    /// Contents the decoder does not read yet, such as `17x3` for three segments of type 17.
    pub unread: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source { Decoded, Remembered }

pub struct Store { dir: PathBuf, options: Options, files: HashMap<u128, Profile>, paths: HashMap<String, u128> }

/// The stable part of a download ticket: the volume path, without the signature that changes on every request.
pub fn path_key(ticket: &str) -> Option<String> {
    let raw = ticket.as_bytes();
    let (mut text, mut i) = (Vec::with_capacity(raw.len()), 0);
    while i < raw.len() {
        let escaped = (raw[i] == b'%').then(|| raw.get(i + 1..i + 3)).flatten()
            .and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        text.push(escaped.unwrap_or(raw[i]));
        i += if escaped.is_some() { 3 } else { 1 };
    }
    let text = String::from_utf8(text).ok()?;
    let key = &text[text.find('\\')?..];
    (key.len() > 1 && !key.contains(char::is_control)).then(|| key.to_string())
}

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

impl Store {
    pub fn open(dir: impl Into<PathBuf>, options: Options) -> io::Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        let mut s = Self { dir, options, files: HashMap::new(), paths: HashMap::new() };
        match fs::read_to_string(s.dir.join(INDEX)) { Ok(text) => s.read_index(&text), Err(e) if e.kind() == io::ErrorKind::NotFound => {}, Err(e) => return Err(e) }
        // The folder is the truth: adopt copies the index lost, forget the size of copies that are gone.
        let mut found = HashMap::new();
        for e in fs::read_dir(&s.dir)? { let e = e?;
            let path = e.path();
            let id = path.file_stem().and_then(|n| n.to_str()).and_then(|n| u128::from_str_radix(n, 16).ok());
            if let (Some(id), true) = (id, path.extension().is_some_and(|x| x == "mesh")) { found.insert(id, e.metadata()?.len()); }
        }
        for p in s.files.values_mut() { p.saved_bytes = 0; }
        for (id, size) in found {
            s.files.entry(id).or_insert_with(|| Profile { last_used_ms: now_ms(), ..Profile::default() }).saved_bytes = size;
        }
        Ok(s)
    }

    fn read_index(&mut self, text: &str) {
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let Some(id) = f.get(1).and_then(|h| u128::from_str_radix(h, 16).ok()) else { eprintln!("knowledge: ignoring malformed index entry"); continue };
            let n = |i: usize| f.get(i).and_then(|x| x.parse().ok()).unwrap_or_else(|| { eprintln!("knowledge: invalid number in index entry"); 0 });
            match f[0] {
                "file" => { self.files.insert(id, Profile { last_used_ms: n(2), uses: n(3), saved_bytes: 0, triangles: n(4), decode_us: n(5), load_us: n(6), unread: f.get(7).unwrap_or(&"").to_string() }); }
                "path" => if let Some(key) = f.get(2) { self.paths.insert(key.to_string(), id); } else { eprintln!("knowledge: ignoring malformed path entry"); },
                _ => eprintln!("knowledge: ignoring unknown index entry"),
            }
        }
    }

    fn mesh_path(&self, id: u128) -> PathBuf { self.dir.join(format!("{id:032x}.mesh")) }

    pub fn profile(&self, content: u128) -> Option<&Profile> { self.files.get(&content) }

    fn load(&mut self, id: u128) -> Option<Model> {
        if self.files.get(&id)?.saved_bytes == 0 { return None; }
        let start = Instant::now();
        let model = fs::read(self.mesh_path(id)).map_err(|e| eprintln!("knowledge: cannot read saved mesh {id:032x}: {e}")).ok().and_then(|bytes| saved::decode(&bytes).or_else(|| { eprintln!("knowledge: invalid saved mesh {id:032x}"); None }));
        let p = self.files.get_mut(&id)?;
        if model.is_none() {
            p.saved_bytes = 0;
            if let Err(e) = fs::remove_file(self.mesh_path(id)) { if e.kind() != io::ErrorKind::NotFound { eprintln!("knowledge: cannot remove saved mesh {id:032x}: {e}"); } }
            return None;
        }
        p.uses += 1;
        p.last_used_ms = now_ms();
        p.load_us = start.elapsed().as_micros() as u64;
        model
    }

    /// Meshes for a file identified only by its server path. Always `None` unless paths are trusted.
    pub fn load_by_path(&mut self, key: &str) -> Option<Model> {
        if !self.options.trust_paths { return None; }
        let id = *self.paths.get(key)?;
        self.load(id)
    }

    /// Meshes for a downloaded file: remembered if these exact bytes were seen before, otherwise decoded and learned.
    /// Failure to save is not an error; the file is simply decoded again next time.
    pub fn open_file(&mut self, bytes: &[u8], key: Option<&str>) -> Result<(Model, Source), DecodeError> {
        let id = fingerprint(bytes);
        if let Some(key) = key { self.paths.insert(key.to_string(), id); }
        if let Some(m) = self.load(id) { return Ok((m, Source::Remembered)); }
        let start = Instant::now();
        let model = nexus_jt::decode(bytes)?;
        let took = start.elapsed();
        let p = self.files.entry(id).or_default();
        p.uses += 1;
        p.last_used_ms = now_ms();
        p.triangles = model.triangles() as u64;
        p.decode_us = took.as_micros() as u64;
        p.unread = model.unread_segments.iter().map(|(k, n)| format!("{k}x{n}")).collect::<Vec<_>>().join(",");
        if took >= self.options.min_decode {
            let copy = saved::encode(&model);
            if copy.len() as u64 <= self.options.max_bytes {
                match write_whole(&self.mesh_path(id), &copy) { Ok(()) => { self.files.entry(id).or_default().saved_bytes = copy.len() as u64; self.evict(); }
                    Err(e) => eprintln!("knowledge: cannot save mesh {id:032x}: {e}"), }
            }
        }
        Ok((model, Source::Decoded))
    }

    fn evict(&mut self) {
        let mut total: u64 = self.files.values().map(|p| p.saved_bytes).sum();
        while total > self.options.max_bytes {
            let oldest = self.files.iter().filter(|(_, p)| p.saved_bytes > 0).min_by_key(|(_, p)| p.last_used_ms).map(|(&id, _)| id);
            let Some(id) = oldest else { return };
            if let Err(e) = fs::remove_file(self.mesh_path(id)) { if e.kind() != io::ErrorKind::NotFound { eprintln!("knowledge: cannot evict mesh {id:032x}: {e}"); return; } }
            if let Some(p) = self.files.get_mut(&id) { total -= p.saved_bytes; p.saved_bytes = 0; }
        }
    }

    /// Write the index. Saved meshes survive without it; timings and paths do not.
    pub fn flush(&self) -> io::Result<()> {
        let mut t = String::new();
        for (id, p) in &self.files {
            t += &format!("file\t{id:032x}\t{}\t{}\t{}\t{}\t{}\t{}\n", p.last_used_ms, p.uses, p.triangles, p.decode_us, p.load_us, p.unread);
        }
        for (key, id) in &self.paths { t += &format!("path\t{id:032x}\t{key}\n"); }
        write_whole(&self.dir.join(INDEX), t.as_bytes())
    }
}

/// Write beside the target and rename, so readers never see half a file.
fn write_whole(path: &Path, data: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&temp, data).and_then(|()| fs::rename(&temp, path)).inspect_err(|_| { if let Err(e) = fs::remove_file(&temp) { if e.kind() != io::ErrorKind::NotFound { eprintln!("knowledge: cannot remove temporary file: {e}"); } } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> { fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tests/c211.jt")).unwrap() }
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nexus-knowledge-{name}-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&dir).unwrap();
        dir
    }
    fn keep_all() -> Options { Options { min_decode: Duration::ZERO, ..Options::default() } }

    #[test] fn remembers_a_file_after_restart_and_survives_damage() {
        let (jt, dir) = (sample(), folder("restart"));
        let mut s = Store::open(&dir, keep_all()).unwrap();
        let (first, source) = s.open_file(&jt, Some("\\vol\\c211.jt")).unwrap();
        assert_eq!(source, Source::Decoded);
        s.flush().unwrap();

        let mut s = Store::open(&dir, keep_all()).unwrap();
        assert_eq!(s.open_file(&jt, None).unwrap(), (first.clone(), Source::Remembered));
        assert!(s.load_by_path("\\vol\\c211.jt").is_none(), "paths are not trusted by default");
        let mut s = Store::open(&dir, Options { trust_paths: true, ..keep_all() }).unwrap();
        assert_eq!(s.load_by_path("\\vol\\c211.jt").as_ref(), Some(&first));

        let copy = s.mesh_path(fingerprint(&jt));
        let mut bytes = fs::read(&copy).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        fs::write(&copy, bytes).unwrap();
        assert_eq!(s.open_file(&jt, None).unwrap(), (first, Source::Decoded));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test] fn deletes_least_recently_used_copies_above_the_limit() {
        let (jt, dir) = (sample(), folder("limit"));
        let size = encode_saved(&nexus_jt::decode(&jt).unwrap()).len() as u64;
        let mut s = Store::open(&dir, Options { max_bytes: size * 5 / 2, ..keep_all() }).unwrap();
        // Bytes after the last segment do not change the geometry, only the identity of the file.
        let files: Vec<Vec<u8>> = (0..3u8).map(|i| { let mut f = jt.clone(); f.push(i); f }).collect();
        for i in [0, 1, 0, 2] { s.open_file(&files[i], None).unwrap(); std::thread::sleep(Duration::from_millis(3)); }
        let saved = files.iter().map(|f| s.profile(fingerprint(f)).unwrap().saved_bytes > 0).collect::<Vec<_>>();
        assert_eq!(saved, [true, false, true]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test] fn path_key_ignores_the_changing_signature() {
        let a = path_key("aaaaZ1004Tx%5cvol%5cpart_1.jt");
        assert_eq!(a.as_deref(), Some("\\vol\\part_1.jt"));
        assert_eq!(a, path_key("bbbbZ1004Ty%5Cvol\\part_1.jt"));
        assert_eq!(path_key("no-path"), None);
    }
}
