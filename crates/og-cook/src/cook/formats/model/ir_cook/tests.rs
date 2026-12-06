use super::*;
use og_conform::IrMaterial;

fn unit_tetrahedron_ir(name: &str) -> CookModelIr {
    let positions = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let normals = vec![
        [-0.577, -0.577, -0.577],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let uvs = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
    let indices = vec![0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3];
    let mut ir = CookModelIr::from_raw_mesh(name, positions, normals, uvs, indices);
    ir.materials.push(IrMaterial {
        name: format!("{name}_mat"),
        base_color: [0.8, 0.2, 0.2, 1.0],
        ..Default::default()
    });
    ir
}

#[test]
fn zero_glb_roundtrip_and_geometry_dedup() {
    let ir_a = unit_tetrahedron_ir("prop_a");
    let ir_b = unit_tetrahedron_ir("prop_b");
    let opts = IrCookOptions {
        collider: true,
        collider_kind: og_physics_data::trimesh::BakeKind::Trimesh,
        raycast: true,
    };
    let stamp = 0xCAFE_BABE_1234_5678u64;

    let out_a = cook_model_ir(&ir_a, &opts, stamp).expect("cook prop_a");
    let out_b = cook_model_ir(&ir_b, &opts, stamp).expect("cook prop_b");

    assert_eq!(out_a.glb_roundtrips, 0);
    assert_eq!(out_a.blob_decode_roundtrips, 0);
    assert_eq!(out_b.glb_roundtrips, 0);
    assert_eq!(out_b.blob_decode_roundtrips, 0);

    // Identical geometry primitives across two distinct models deduplicate to ONE
    // content-addressed `_geom/<blake3>` chunk ID with bit-identical chunk bytes.
    assert_eq!(out_a.geometry_chunk_ids.len(), 1);
    assert_eq!(out_a.geometry_chunk_ids, out_b.geometry_chunk_ids);
    let chunk_id = &out_a.geometry_chunk_ids[0];
    assert!(format::is_geometry_chunk(chunk_id));
    assert_eq!(
        out_a.geometry_chunks.get(chunk_id),
        out_b.geometry_chunks.get(chunk_id),
        "deduplicated GeometryChunk bytes must be bit-identical"
    );

    // Both cooked models decode with mandatory stamp check and retain in-memory colliders.
    let aligned_a = og_blob::AlignedBytes::from_slice(&out_a.model_blob);
    let decoded_a = crate::runtime::Bundle::decode_model("base/models/prop_a", &aligned_a, stamp)
        .expect("decode prop_a");
    assert_eq!(decoded_a.primitives.len(), 1);
    assert_ne!(decoded_a.primitives[0].geom_hash, 0);
    assert!(
        decoded_a.primitives[0].collider.is_some(),
        "in-memory collider bake must be embedded in og.Model"
    );

    // Content-addressed GeometryChunk decodes cleanly via GeometryChunkView.
    let chunk_bytes = og_blob::AlignedBytes::from_slice(&out_a.geometry_chunks[chunk_id]);
    let chunk_view = crate::runtime::GeometryChunkView::open(&chunk_bytes, chunk_id, stamp)
        .expect("open GeometryChunkView");
    let mut scratch = og_bundle::meshopt_codec::MeshoptScratch::default();
    let fine = chunk_view.decode_fine(&mut scratch).expect("decode fine");
    assert_eq!(fine.indices.len(), 12);
}
