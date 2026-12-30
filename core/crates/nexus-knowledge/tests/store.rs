use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use nexus_jt::Model;
use nexus_knowledge::{encode_saved, fingerprint, Options, Store};

#[test]
fn saved_mesh_and_path_survive_restart() {
    let dir = std::env::temp_dir().join(format!(
        "nexus-knowledge-index-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let id = fingerprint(b"cached");
    let model = Model::default();
    fs::write(dir.join(format!("{id:032x}.mesh")), encode_saved(&model)).unwrap();
    fs::write(dir.join("knowledge.tsv"), format!("path\t{id:032x}\t\\vol\\cached.jt\n")).unwrap();

    let options = Options { trust_paths: true, ..Options::default() };
    let mut store = Store::open(&dir, options.clone()).unwrap();
    assert_eq!(store.load_by_path("\\vol\\cached.jt"), Some(model.clone()));
    store.flush().unwrap();
    let mut store = Store::open(&dir, options).unwrap();
    assert_eq!(store.load_by_path("\\vol\\cached.jt"), Some(model));
    assert_eq!(store.profile(id).unwrap().uses, 2);
    fs::remove_dir_all(dir).unwrap();
}
