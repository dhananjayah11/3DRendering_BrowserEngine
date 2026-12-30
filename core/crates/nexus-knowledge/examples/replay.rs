//! `replay <folder of JTs> <store folder>`: open every file through the store and compare first and repeat times.

use std::{env, fs, time::Instant};

use nexus_knowledge::{Options, Source, Store};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (dir, store) = (env::args().nth(1).ok_or("usage: replay <jts> <store>")?, env::args().nth(2).ok_or("usage: replay <jts> <store>")?);
    let files: Vec<_> = fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jt"))
        .map(|p| fs::read(&p).map(|b| (p, b))).collect::<Result<_, _>>()?;
    for round in 1..=2 {
        let mut s = Store::open(&store, Options::default())?;
        let (mut total, mut remembered) = (0.0, 0);
        for (path, bytes) in &files {
            let start = Instant::now();
            let result = s.open_file(bytes, None);
            let ms = start.elapsed().as_secs_f64() * 1e3;
            if let Ok((_, source)) = result { total += ms; remembered += usize::from(source == Source::Remembered); }
            if bytes.len() > 5_000_000 { println!("round {round}: {} {ms:.1} ms", path.display()); }
        }
        s.flush()?;
        println!("round {round}: {total:.0} ms, {remembered} remembered");
    }
    Ok(())
}
