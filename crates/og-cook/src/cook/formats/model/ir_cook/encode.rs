use super::*;

pub(super) struct QuantInfo {
    pub(super) attributes: u32,
    pub(super) stride: usize,
    pub(super) lo: Vec3,
    pub(super) scale: Vec3,
    pub(super) uv_lo: [f32; 2],
    pub(super) uv_scale: [f32; 2],
}

#[allow(clippy::type_complexity)]
pub(super) fn encode_ir_primitive(
    prim: &IrPrimitive,
    build_bvh: bool,
) -> Result<
    (
        Vec<u8>,
        Vec<u8>,
        QuantInfo,
        Vec<BvhNodeRow>,
        Vec<u32>,
        og_physics_data::MeshDesc,
    ),
    CookError,
> {
    let vcount = prim.positions.len();
    if vcount == 0 || prim.indices.is_empty() {
        return Err(CookError("CookModelIr primitive has no geometry".into()));
    }
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for &p in &prim.positions {
        let v = Vec3::from_array(p);
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let scale = (hi - lo).max(Vec3::splat(1e-6));

    let has_uv = prim.uvs.len() == vcount;
    let has_color = prim.colors.len() == vcount;
    let has_tangent = prim.tangents.len() == vcount;

    let mut attributes = attr::NORMAL;
    let mut stride = 12usize;
    if has_uv {
        attributes |= attr::UV;
        stride += 4;
    }
    if has_color {
        attributes |= attr::COLOR;
        stride += 4;
    }
    if has_tangent {
        attributes |= attr::TANGENT;
    }

    let (uv_lo, uv_scale) = if has_uv {
        let mut ulo = [f32::MAX; 2];
        let mut uhi = [f32::MIN; 2];
        for &uv in &prim.uvs {
            ulo[0] = ulo[0].min(uv[0]);
            ulo[1] = ulo[1].min(uv[1]);
            uhi[0] = uhi[0].max(uv[0]);
            uhi[1] = uhi[1].max(uv[1]);
        }
        (
            ulo,
            [(uhi[0] - ulo[0]).max(1e-6), (uhi[1] - ulo[1]).max(1e-6)],
        )
    } else {
        ([0.0; 2], [0.0; 2])
    };

    let q16 = |v: f32, off: f32, sc: f32| -> u16 {
        (((v - off) / sc).clamp(0.0, 1.0) * 65535.0).round() as u16
    };

    let mut packed = Vec::with_capacity(vcount * stride);
    let mut deq_positions = Vec::with_capacity(vcount);
    for i in 0..vcount {
        let p = prim.positions[i];
        let qx = q16(p[0], lo.x, scale.x);
        let qy = q16(p[1], lo.y, scale.y);
        let qz = q16(p[2], lo.z, scale.z);
        deq_positions.push(Vec3::new(
            lo.x + qx as f32 / 65535.0 * scale.x,
            lo.y + qy as f32 / 65535.0 * scale.y,
            lo.z + qz as f32 / 65535.0 * scale.z,
        ));
        let n = prim
            .normals
            .get(i)
            .copied()
            .map(Vec3::from_array)
            .unwrap_or(Vec3::Y)
            .normalize_or_zero();
        let oct = oct_encode_vec3(n);
        let tang = if has_tangent {
            format::tangent_pack(format::oct_decode(oct), prim.tangents[i])
        } else {
            0u16
        };
        packed.extend_from_slice(&qx.to_le_bytes());
        packed.extend_from_slice(&qy.to_le_bytes());
        packed.extend_from_slice(&qz.to_le_bytes());
        packed.extend_from_slice(&tang.to_le_bytes());
        packed.extend_from_slice(&oct[0].to_le_bytes());
        packed.extend_from_slice(&oct[1].to_le_bytes());
        if has_uv {
            let uv = prim.uvs[i];
            let qu = q16(uv[0], uv_lo[0], uv_scale[0]);
            let qv = q16(uv[1], uv_lo[1], uv_scale[1]);
            packed.extend_from_slice(&qu.to_le_bytes());
            packed.extend_from_slice(&qv.to_le_bytes());
        }
        if has_color {
            packed.extend_from_slice(&prim.colors[i]);
        }
    }

    let vbytes = encode_vertices(&packed, vcount, stride).map_err(CookError)?;
    let ibytes = meshopt::encode_index_buffer(&prim.indices, vcount)
        .map_err(|e| CookError(format!("meshopt: {e}")))?;

    let (bvh_nodes, bvh_tris) = if build_bvh {
        let mesh_data = og_render_data::MeshData {
            vertices: deq_positions
                .iter()
                .map(|&pos| og_render_data::Vertex {
                    position: pos.to_array(),
                    normal: [0.0, 1.0, 0.0],
                    uv: [0.0, 0.0],
                    color: [1.0; 4],
                    tangent: [0.0; 4],
                })
                .collect(),
            indices: prim.indices.clone(),
        };
        let bvh = og_render_data::geometry::Bvh::build(&mesh_data);
        let qv = |v: f32, o: f32, s: f32| -> u32 {
            (((v - o) / s).clamp(0.0, 1.0) * 65535.0).round() as u32 & 0xffff
        };
        let nodes = bvh
            .node_list()
            .iter()
            .map(|n| BvhNodeRow {
                min_xy: qv(n.min.x, lo.x, scale.x) | (qv(n.min.y, lo.y, scale.y) << 16),
                min_z_max_x: qv(n.min.z, lo.z, scale.z) | (qv(n.max.x, lo.x, scale.x) << 16),
                max_yz: qv(n.max.y, lo.y, scale.y) | (qv(n.max.z, lo.z, scale.z) << 16),
                first: n.first,
                count: n.count,
            })
            .collect();
        (nodes, bvh.order().to_vec())
    } else {
        (Vec::new(), Vec::new())
    };

    let collider_mesh = og_physics_data::MeshDesc {
        positions: deq_positions,
        indices: prim.indices.as_chunks::<3>().0.to_vec(),
    };

    Ok((
        vbytes,
        ibytes,
        QuantInfo {
            attributes,
            stride,
            lo,
            scale,
            uv_lo,
            uv_scale,
        },
        bvh_nodes,
        bvh_tris,
        collider_mesh,
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_geometry_chunk_blob(
    geom_words: [u32; 4],
    vcount: u32,
    quant: &QuantInfo,
    lod_row: &LodRow,
    vbytes: &[u8],
    ibytes: &[u8],
    bvh_nodes: &[BvhNodeRow],
    bvh_tris: &[u32],
    cook_stamp: u64,
) -> Vec<u8> {
    let meta = GeometryChunkMeta {
        geom_hash_0: geom_words[0],
        geom_hash_1: geom_words[1],
        geom_hash_2: geom_words[2],
        geom_hash_3: geom_words[3],
        attributes: quant.attributes,
        vertex_count: vcount,
        vertex_stride: quant.stride as u32,
        index_count: lod_row.index_count,
        cluster_index_count: 0,
        lod_count: 1,
        coarsest_lod: 0,
        coarse_vertex_count: vcount,
        coarse_index_count: lod_row.index_count,
        cluster_count: 0,
        bvh_node_count: bvh_nodes.len() as u32,
        bvh_tri_count: bvh_tris.len() as u32,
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
    };
    let mut w = BlobWriter::new(format::GeometryChunk::type_hash(), cook_stamp);
    w.table("meta", &[meta], row_hash::<GeometryChunkMeta>())
        .table("lods", std::slice::from_ref(lod_row), row_hash::<LodRow>())
        .raw("coarse_vertices", vbytes.to_vec(), 16)
        .raw("coarse_indices", ibytes.to_vec(), 16)
        .raw("vertices", vbytes.to_vec(), 16)
        .raw("indices", ibytes.to_vec(), 16)
        .raw(
            "bvh_nodes",
            compress_bvh(bytemuck::cast_slice(bvh_nodes)),
            16,
        )
        .raw("bvh_tris", compress_bvh(bytemuck::cast_slice(bvh_tris)), 16);
    w.finish()
}

fn oct_encode_vec3(n: Vec3) -> [i16; 2] {
    let l1 = n.x.abs() + n.y.abs() + n.z.abs();
    if l1 <= 1e-12 {
        return [0, 0];
    }
    let mut x = n.x / l1;
    let mut y = n.y / l1;
    if n.z < 0.0 {
        let (ox, oy) = (x, y);
        x = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        y = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
    }
    [
        (x.clamp(-1.0, 1.0) * 32767.0).round() as i16,
        (y.clamp(-1.0, 1.0) * 32767.0).round() as i16,
    ]
}

pub(super) fn default_material_row(name_offset: u32, name_len: u32) -> MaterialRow {
    MaterialRow {
        base_r: 1.0,
        base_g: 1.0,
        base_b: 1.0,
        base_a: 1.0,
        roughness: 0.5,
        normal_scale: 1.0,
        occlusion_strength: 1.0,
        alpha_cutoff: 0.5,
        base_color_texture: NONE,
        metallic_roughness_texture: NONE,
        normal_texture: NONE,
        emissive_texture: NONE,
        occlusion_texture: NONE,
        clearcoat_texture: NONE,
        clearcoat_roughness_texture: NONE,
        clearcoat_normal_texture: NONE,
        sheen_color_texture: NONE,
        sheen_roughness_texture: NONE,
        transmission_texture: NONE,
        thickness_texture: NONE,
        iridescence_texture: NONE,
        iridescence_thickness_texture: NONE,
        anisotropy_texture: NONE,
        name_offset,
        name_len,
        map_scale_x: 1.0,
        map_scale_y: 1.0,
        mr_scale_x: 1.0,
        mr_scale_y: 1.0,
        normal_scale_x: 1.0,
        normal_scale_y: 1.0,
        emissive_scale_x: 1.0,
        emissive_scale_y: 1.0,
        occlusion_scale_x: 1.0,
        occlusion_scale_y: 1.0,
        ..Default::default()
    }
}
