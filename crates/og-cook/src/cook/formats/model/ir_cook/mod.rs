//! Direct zero-roundtrip [`og_conform::CookModelIr`] -> `.ogb` encoder.
//!
//! Eliminates all internal GLB encode/decode round-trips across procedural
//! (`ModelProgram`), voxel, district, fracture, and HLOD pipelines:
//! - Quantizes & meshopt-encodes `IrPrimitive`s directly in memory.
//! - Emits content-addressed `og.GeometryChunk` blobs (`_geom/<blake3>`) with
//!   separate Stage-1 coarse LOD, Stage-2 fine LOD, and Stage-3 LZ4 BVH sections.
//! - Bakes physics colliders directly from in-memory LOD 0 vertices/indices
//!   (0 GLB round-trips, 0 `.ogb` decode round-trips).

use super::blob::colliders_from_memory;
use super::primitive::{compress_bvh, encode_vertices};
use crate::cook::CookError;
use crate::format::{self, *};
use glam::Vec3;
use og_blob::BlobWriter;
use og_conform::{CookModelIr, IrPrimitive};
use std::collections::BTreeMap;

/// Options for direct in-memory [`cook_model_ir`].
#[derive(Clone, Debug)]
pub struct IrCookOptions {
    pub collider: bool,
    pub collider_kind: og_physics_data::trimesh::BakeKind,
    pub raycast: bool,
}

impl Default for IrCookOptions {
    fn default() -> Self {
        Self {
            collider: false,
            collider_kind: og_physics_data::trimesh::BakeKind::Trimesh,
            raycast: true,
        }
    }
}

/// Output of [`cook_model_ir`]: the model `.ogb` blob, its deduplicated
/// content-addressed `og.GeometryChunk` blobs (`_geom/<hex32>` -> bytes),
/// and deterministic cook stats.
#[derive(Clone, Debug)]
pub struct CookedIrOutput {
    pub model_blob: Vec<u8>,
    pub geometry_chunks: BTreeMap<String, Vec<u8>>,
    pub geometry_chunk_ids: Vec<String>,
    pub triangles: u32,
    pub vertices: u32,
    pub texture_bytes: u64,
    pub glb_roundtrips: u32,
    pub blob_decode_roundtrips: u32,
}

struct StrPool {
    buf: Vec<u8>,
}

impl StrPool {
    fn new() -> Self {
        Self { buf: Vec::new() }
    }
    fn add(&mut self, s: &str) -> (u32, u32) {
        let off = self.buf.len() as u32;
        self.buf.extend_from_slice(s.as_bytes());
        (off, s.len() as u32)
    }
}

/// Encodes an in-memory [`CookModelIr`] directly to `og.Model` + content-addressed
/// `og.GeometryChunk` blobs with 0 GLB round-trips and 0 `.ogb` decode round-trips.
pub fn cook_model_ir(
    ir: &CookModelIr,
    opts: &IrCookOptions,
    cook_stamp: u64,
) -> Result<CookedIrOutput, CookError> {
    let mut strings = StrPool::new();
    let mut prim_rows = Vec::with_capacity(ir.primitives.len());
    let mut geom_refs = Vec::with_capacity(ir.primitives.len());
    let mut lod_rows = Vec::with_capacity(ir.primitives.len());
    let mut vertices_all = Vec::<u8>::new();
    let mut indices_all = Vec::<u8>::new();
    let mut bvh_nodes_all = Vec::<BvhNodeRow>::new();
    let mut bvh_tris_all = Vec::<u32>::new();
    let mut collider_meshes: Vec<Option<og_physics_data::MeshDesc>> =
        Vec::with_capacity(ir.primitives.len());
    let mut geometry_chunks: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut geometry_chunk_ids: Vec<String> = Vec::with_capacity(ir.primitives.len());

    let mut total_tris = 0u32;
    let mut total_verts = 0u32;

    for (pi, prim) in ir.primitives.iter().enumerate() {
        let geom_hash = if prim.geometry_hash == [0u8; 16] {
            prim.compute_geometry_hash()
        } else {
            prim.geometry_hash
        };
        let geom_words = format::geom_hash_words(&geom_hash);
        let chunk_id = format::geometry_chunk_id(&geom_hash);
        geometry_chunk_ids.push(chunk_id.clone());

        let (vbytes, ibytes, quant, bvh_n, bvh_t, lod0_mesh) =
            encode_ir_primitive(prim, opts.raycast)?;

        while !vertices_all.len().is_multiple_of(4) {
            vertices_all.push(0);
        }
        while !indices_all.len().is_multiple_of(4) {
            indices_all.push(0);
        }

        let v_off = vertices_all.len() as u32;
        let i_off = indices_all.len() as u32;
        let lod_first = lod_rows.len() as u32;
        let bvh_n_first = bvh_nodes_all.len() as u32;
        let bvh_t_first = bvh_tris_all.len() as u32;

        vertices_all.extend_from_slice(&vbytes);
        indices_all.extend_from_slice(&ibytes);
        bvh_nodes_all.extend_from_slice(&bvh_n);
        bvh_tris_all.extend_from_slice(&bvh_t);

        let lod_row = LodRow {
            index_first: 0,
            index_count: prim.indices.len() as u32,
            error: 0.0,
            cluster_first: 0,
            cluster_count: 0,
            material: NONE,
            leaf_scale: 1.0,
        };
        lod_rows.push(lod_row);

        // Emit deduplicated content-addressed `og.GeometryChunk` once per unique hash.
        geometry_chunks.entry(chunk_id.clone()).or_insert_with(|| {
            build_geometry_chunk_blob(
                geom_words,
                prim.positions.len() as u32,
                &quant,
                &lod_row,
                &vbytes,
                &ibytes,
                &bvh_n,
                &bvh_t,
                cook_stamp,
            )
        });

        let mat_idx = prim.material.unwrap_or(0);
        let (chunk_id_offset, chunk_id_len) = strings.add(&chunk_id);
        let mut ref_flags = 0u32;
        if opts.collider {
            ref_flags |= format::geom_ref_flag::HAS_COLLIDER;
        }
        if !bvh_n.is_empty() {
            ref_flags |= format::geom_ref_flag::HAS_BVH;
        }
        geom_refs.push(GeometryRefRow {
            chunk_id_offset,
            chunk_id_len,
            geom_hash_0: geom_words[0],
            geom_hash_1: geom_words[1],
            geom_hash_2: geom_words[2],
            geom_hash_3: geom_words[3],
            material: mat_idx,
            flags: ref_flags,
        });

        prim_rows.push(PrimitiveRow {
            material: mat_idx,
            attributes: quant.attributes,
            vertex_count: prim.positions.len() as u32,
            vertex_stride: quant.stride as u32,
            vertex_offset: v_off,
            vertex_size: vbytes.len() as u32,
            index_offset: i_off,
            index_size: ibytes.len() as u32,
            index_count: prim.indices.len() as u32,
            cluster_index_offset: 0,
            cluster_index_size: 0,
            lod_first,
            lod_count: 1,
            pos_offset_x: quant.lo.x,
            pos_offset_y: quant.lo.y,
            pos_offset_z: quant.lo.z,
            pos_scale_x: quant.scale.x,
            pos_scale_y: quant.scale.y,
            pos_scale_z: quant.scale.z,
            uv_offset_x: quant.uv_lo[0],
            uv_offset_y: quant.uv_lo[1],
            uv_scale_x: quant.uv_scale[0],
            uv_scale_y: quant.uv_scale[1],
            bvh_node_first: bvh_n_first,
            bvh_node_count: bvh_n.len() as u32,
            bvh_tri_first: bvh_t_first,
            bvh_tri_count: bvh_t.len() as u32,
            geom_hash_0: geom_words[0],
            geom_hash_1: geom_words[1],
            geom_hash_2: geom_words[2],
            geom_hash_3: geom_words[3],
        });

        collider_meshes.push(opts.collider.then_some(lod0_mesh));
        total_tris += (prim.indices.len() / 3) as u32;
        total_verts += prim.positions.len() as u32;
        let _ = pi;
    }

    let mut mesh_rows = Vec::with_capacity(ir.meshes.len().max(1));
    if ir.meshes.is_empty() && !prim_rows.is_empty() {
        let (name_offset, name_len) = strings.add("mesh");
        mesh_rows.push(MeshRow {
            primitive_first: 0,
            primitive_count: prim_rows.len() as u32,
            name_offset,
            name_len,
        });
    } else {
        for m in &ir.meshes {
            let (name_offset, name_len) = strings.add(&m.name);
            let first = m.primitives.first().copied().unwrap_or(0);
            mesh_rows.push(MeshRow {
                primitive_first: first,
                primitive_count: m.primitives.len() as u32,
                name_offset,
                name_len,
            });
        }
    }

    let mut mat_rows = Vec::with_capacity(ir.materials.len().max(1));
    if ir.materials.is_empty() {
        let (name_offset, name_len) = strings.add("default");
        mat_rows.push(default_material_row(name_offset, name_len));
    } else {
        for m in &ir.materials {
            let (name_offset, name_len) = strings.add(&m.name);
            let mut row = default_material_row(name_offset, name_len);
            row.base_r = m.base_color[0];
            row.base_g = m.base_color[1];
            row.base_b = m.base_color[2];
            row.base_a = m.base_color[3];
            row.emissive_r = m.emissive[0];
            row.emissive_g = m.emissive[1];
            row.emissive_b = m.emissive[2];
            row.metallic = m.metallic;
            row.roughness = m.roughness;
            row.normal_scale = m.normal_scale;
            row.occlusion_strength = m.occlusion_strength;
            row.alpha_mode = m.alpha_mode;
            row.alpha_cutoff = m.alpha_cutoff;
            row.double_sided = u32::from(m.double_sided);
            row.unlit = u32::from(m.unlit);
            mat_rows.push(row);
        }
    }

    let mut node_rows = Vec::with_capacity(ir.nodes.len().max(1));
    if ir.nodes.is_empty() && !mesh_rows.is_empty() {
        let (name_offset, name_len) = strings.add("root");
        node_rows.push(NodeRow {
            parent: NONE,
            mesh: 0,
            name_offset,
            name_len,
            tx: 0.0,
            ty: 0.0,
            tz: 0.0,
            rx: 0.0,
            ry: 0.0,
            rz: 0.0,
            rw: 1.0,
            sx: 1.0,
            sy: 1.0,
            sz: 1.0,
            visible: 1,
        });
    } else {
        for n in &ir.nodes {
            let (name_offset, name_len) = strings.add(&n.name);
            node_rows.push(NodeRow {
                parent: n.parent.unwrap_or(NONE),
                mesh: n.mesh.unwrap_or(NONE),
                name_offset,
                name_len,
                tx: n.translation[0],
                ty: n.translation[1],
                tz: n.translation[2],
                rx: n.rotation[0],
                ry: n.rotation[1],
                rz: n.rotation[2],
                rw: n.rotation[3],
                sx: n.scale[0],
                sy: n.scale[1],
                sz: n.scale[2],
                visible: u32::from(n.visible),
            });
        }
    }

    let mut scene_rows = Vec::new();
    let mut roots: Vec<u32> = Vec::new();
    if ir.scenes.is_empty() && !node_rows.is_empty() {
        let (name_offset, name_len) = strings.add("scene");
        roots.push(0);
        scene_rows.push(SceneRow {
            root_first: 0,
            root_count: 1,
            name_offset,
            name_len,
        });
    } else {
        for sc in &ir.scenes {
            let (name_offset, name_len) = strings.add(&sc.name);
            let root_first = roots.len() as u32;
            roots.extend_from_slice(&sc.roots);
            scene_rows.push(SceneRow {
                root_first,
                root_count: sc.roots.len() as u32,
                name_offset,
                name_len,
            });
        }
    }

    let (mn, mx) = ir.bounds();
    let meta = ModelMeta {
        primitive_count: prim_rows.len() as u32,
        mesh_count: mesh_rows.len() as u32,
        material_count: mat_rows.len() as u32,
        texture_count: 0,
        node_count: node_rows.len() as u32,
        scene_count: scene_rows.len() as u32,
        default_scene: ir
            .default_scene
            .unwrap_or(if scene_rows.is_empty() { NONE } else { 0 }),
        skipped_animations: ir.animations.len() as u32,
        skipped_skins: ir.skins.len() as u32,
        min_x: mn[0],
        min_y: mn[1],
        min_z: mn[2],
        max_x: mx[0],
        max_y: mx[1],
        max_z: mx[2],
    };

    let mut w = BlobWriter::new(format::Model::type_hash(), cook_stamp);
    w.table("meta", &[meta], row_hash::<ModelMeta>())
        .table("primitives", &prim_rows, row_hash::<PrimitiveRow>())
        .table("geometry_refs", &geom_refs, row_hash::<GeometryRefRow>())
        .table("lods", &lod_rows, row_hash::<LodRow>())
        .table(
            "clusters",
            &Vec::<ClusterRow>::new(),
            row_hash::<ClusterRow>(),
        )
        .table("meshes", &mesh_rows, row_hash::<MeshRow>())
        .table("materials", &mat_rows, row_hash::<MaterialRow>())
        .table(
            "textures",
            &Vec::<TextureRefRow>::new(),
            row_hash::<TextureRefRow>(),
        )
        .table("nodes", &node_rows, row_hash::<NodeRow>())
        .table("scenes", &scene_rows, row_hash::<SceneRow>())
        .table("roots", &roots, 0)
        .raw("strings", strings.buf, 1)
        .raw("vertices", vertices_all, 16)
        .raw("indices", indices_all, 16)
        .raw("cluster_indices", Vec::<u8>::new(), 16)
        .raw(
            "bvh_nodes",
            compress_bvh(bytemuck::cast_slice(&bvh_nodes_all)),
            4,
        )
        .raw(
            "bvh_tris",
            compress_bvh(bytemuck::cast_slice(&bvh_tris_all)),
            4,
        )
        .table("lights", &Vec::<LightRow>::new(), row_hash::<LightRow>())
        .table(
            "instances",
            &Vec::<InstanceRow>::new(),
            row_hash::<InstanceRow>(),
        )
        .table(
            "variants",
            &Vec::<VariantRow>::new(),
            row_hash::<VariantRow>(),
        )
        .table(
            "variant_mappings",
            &Vec::<VariantMappingRow>::new(),
            row_hash::<VariantMappingRow>(),
        )
        .table(
            "impostors",
            &Vec::<ImpostorRow>::new(),
            row_hash::<ImpostorRow>(),
        );

    if opts.collider {
        let (section, _) = colliders_from_memory(&collider_meshes, opts.collider_kind)?;
        w.raw("colliders", section, 4);
    }

    Ok(CookedIrOutput {
        model_blob: w.finish(),
        geometry_chunks,
        geometry_chunk_ids,
        triangles: total_tris,
        vertices: total_verts,
        texture_bytes: ir.texture_bytes(),
        glb_roundtrips: 0,
        blob_decode_roundtrips: 0,
    })
}

mod encode;
use encode::{build_geometry_chunk_blob, default_material_row, encode_ir_primitive};
#[cfg(test)]
mod tests;
