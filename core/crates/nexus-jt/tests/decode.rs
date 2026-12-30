use nexus_jt::{decode, decode_with_threads};

fn file(name: &str) -> Vec<u8> { std::fs::read(format!("{}/../../../tests/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap() }
fn sample() -> Vec<u8> { file("c211.jt") }

#[test]
fn decodes_a_real_assembly_the_same_way_on_any_number_of_threads() {
    let jt = sample();
    let m = decode_with_threads(&jt, 1).unwrap();
    assert_eq!((m.parts.len(), m.triangles(), m.failed_shapes), (244, 12646, 0));
    assert_eq!(m, decode_with_threads(&jt, 8).unwrap());
}

#[test]
fn reads_the_annotations_the_server_refers_to() {
    let m = decode(&file("pmi_sample.jt")).unwrap();
    assert_eq!(m.warnings, Vec::<String>::new());
    assert_eq!(m.annotations.len(), 9);
    let a = m.annotations.iter().find(|a| a.id == "dcb25814-ae6c-4e01-9673-65132cd914b0").unwrap();
    assert_eq!(a.name, "Linear Dimension (27)");
    // Two extension lines and the dimension line, which is as long as the part: 225 mm.
    assert_eq!(a.lines.len(), 3 * 6);
    assert_eq!(a.lines[..6], [0.0, 225.0, 30.0, 0.0, 225.0, 72.0]);
    // Its text stands in the middle of that line.
    let middle = (0..4).map(|i| a.frame[i * 3 + 1]).sum::<f32>() / 4.0;
    assert!((middle - 112.5).abs() < 2.0, "{middle}");
    assert!(m.annotations.iter().all(|a| !a.triangles.is_empty() && a.frame.len() == 12));
}

#[test]
fn damaged_files_never_panic() {
    for jt in [sample(), file("pmi_sample.jt")] {
        for end in (0..jt.len()).step_by(jt.len() / 40) { let _ = decode(&jt[..end]); }
        let mut seed = 1u32;
        let mut random = |limit: usize| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as usize % limit };
        for round in 0..60 {
            let mut bad = jt.clone();
            for _ in 0..200 {
                let at = random(jt.len());
                bad[at] ^= 1 << random(8);
            }
            // Keep the header readable in most rounds so the damage reaches the inner readers.
            if round % 4 != 0 { bad[..200].copy_from_slice(&jt[..200]); }
            let _ = decode(&bad);
        }
    }
}
