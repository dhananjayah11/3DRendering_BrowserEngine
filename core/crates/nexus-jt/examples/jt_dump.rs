//! `jt_dump <folder> [out]`: decode every JT in a folder, print timings, and optionally write raw results for comparison.

use std::{env, fs, io::Write, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = env::args().nth(1).ok_or("usage: jt_dump <folder> [out]")?;
    let out = env::args().nth(2);
    let (mut one, mut all, mut files) = (0.0, 0.0, 0);
    let mut paths: Vec<_> = fs::read_dir(dir)?.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jt"))).collect();
    paths.sort();
    for path in paths {
        let (bytes, name) = (fs::read(&path)?, path.file_name().unwrap_or_default().to_string_lossy().into_owned());
        let median = |threads: Option<usize>| {
            let mut t: Vec<f64> = (0..7).map(|_| {
                let start = Instant::now();
                let _ = std::hint::black_box(match threads { Some(n) => nexus_jt::decode_with_threads(&bytes, n), None => nexus_jt::decode(&bytes) });
                start.elapsed().as_secs_f64() * 1e3
            }).collect();
            t.sort_by(f64::total_cmp);
            t[3]
        };
        let mut w = Vec::new();
        match nexus_jt::decode(&bytes) {
            Err(e) => { println!("{name}: {e}"); write!(w, "ERR {e}")?; }
            Ok(m) => {
                let (a, b) = (median(Some(1)), median(None));
                one += a; all += b; files += 1;
                println!("{name}: {} bytes, {} parts, {} meshes, {} triangles, {} annotations, {} failed, unread {:?}, 1 core {a:.2} ms, all cores {b:.2} ms",
                    bytes.len(), m.parts.len(), m.meshes.len(), m.triangles(), m.annotations.len(), m.failed_shapes, m.unread_segments);
                for p in &m.parts {
                    let mesh = &m.meshes[p.mesh as usize];
                    let color = p.color.map_or("null".into(), |c| c.map(|x| x.to_bits().to_string()).join(","));
                    writeln!(w, "{}|{}|{color}|{}|{}|{}", p.id, p.name.as_deref().unwrap_or("null"), mesh.positions.len(), mesh.normals.len(), mesh.indices.len())?;
                    for x in p.transform.iter().chain(&mesh.positions).chain(&mesh.normals) { w.extend(x.to_le_bytes()); }
                    for x in &mesh.indices { w.extend(x.to_le_bytes()); }
                }
            }
        }
        if let Some(out) = &out { fs::write(format!("{out}/{name}.rsdump"), w)?; }
    }
    println!("TOTAL {files} decoded: 1 core {one:.0} ms, all cores {all:.0} ms");
    Ok(())
}
