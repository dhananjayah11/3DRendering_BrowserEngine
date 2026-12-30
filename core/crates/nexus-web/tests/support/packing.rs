use super::*;
use std::sync::Arc;

#[test]
fn packs_mesh_offsets_and_transformed_bounds() {
    let mesh = nexus_jt::Mesh {
        positions: vec![0., 0., 0., 2., 0., 0., 0., 3., 0.],
        normals: vec![],
        indices: vec![0, 1, 2],
    };
    let model = nexus_jt::Model {
        version: "10.5".into(),
        meshes: vec![Arc::new(mesh)],
        parts: vec![nexus_jt::Part {
            id: "part".into(), name: None, color: None, mesh: 0,
            transform: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 10., 20., 30., 1.],
        }],
        ..Default::default()
    };
    let out = pack_model(&model);
    let len = u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
    let header: Value = serde_json::from_slice(&out[4..4 + len]).unwrap();
    assert_eq!(header["meshes"][0]["positions"], json!([0, 9]));
    assert_eq!(header["meshes"][0]["indices"], json!([9, 3]));
    assert_eq!(header["parts"][0]["min"], json!([10., 20., 30.]));
    assert_eq!(header["parts"][0]["max"], json!([12., 23., 30.]));
    let start = (4 + len).next_multiple_of(4);
    assert_eq!(out.len() - start, 12 * 4);
    assert_eq!(u32::from_le_bytes(out[start + 44..start + 48].try_into().unwrap()), 2);
}
