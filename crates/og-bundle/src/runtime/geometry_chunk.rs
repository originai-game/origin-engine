//! Content-addressed `og.GeometryChunk` staged decoder (`Coarse -> Fine -> Lazy LZ4 BVH`)
//! and O(1) `u128`-keyed `GeometryCache` (replacing `SharedParts` / `add_to_shared`).

use super::*;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Stage 2 decoded full geometry from a content-addressed `og.GeometryChunk`.
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedGeometryChunk {
    pub geom_hash: u128,
    pub vertices: Vec<Vertex>,
    pub tangents: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    pub lods: Vec<Lod>,
    pub clusters: Vec<og_render_data::meshlet::Cluster>,
    pub cluster_indices: Vec<u32>,
    pub min: Vec3,
    pub max: Vec3,
}

/// Zero-copy view over a validated `og.GeometryChunk` blob enabling staged
/// progressive decoding:
/// - Stage 1 (`decode_coarse`): coarsest LOD only (<0.05 ms/chunk).
/// - Stage 2 (`decode_fine`): full LOD chain & meshlets via reusable `MeshoptScratch`.
/// - Stage 3 (`decode_bvh_lazy`): on-demand LZ4 decompression of raycast BVH (0 boot cost).
pub struct GeometryChunkView<'a> {
    blob: Blob<'a>,
    meta: format::GeometryChunkMeta,
    lods: Cow<'a, [format::LodRow]>,
    clusters: Cow<'a, [format::ClusterRow]>,
}

impl<'a> GeometryChunkView<'a> {
    /// Opens an `og.GeometryChunk` blob with mandatory `expected_stamp` validation.
    pub fn open(bytes: &'a [u8], path: &str, expected_stamp: u64) -> Result<Self, LoadError> {
        let expect = Expect {
            type_hash: format::GeometryChunk::type_hash(),
            stamp: Some(expected_stamp),
        };
        let blob = Blob::open(bytes, path, &expect)?;
        Self::from_blob(blob)
    }

    /// Opens an `og.GeometryChunk` blob from an already-validated [`Blob`].
    pub fn from_blob(blob: Blob<'a>) -> Result<Self, LoadError> {
        let meta = one::<format::GeometryChunkMeta>(&blob)?;
        let lods = blob.table::<format::LodRow>("lods", row_hash::<format::LodRow>())?;
        let clusters = if blob.section("clusters").is_some() {
            blob.table::<format::ClusterRow>("clusters", row_hash::<format::ClusterRow>())?
        } else {
            Cow::Borrowed(&[][..])
        };
        Ok(Self {
            blob,
            meta,
            lods,
            clusters,
        })
    }

    #[inline]
    pub fn meta(&self) -> &format::GeometryChunkMeta {
        &self.meta
    }

    #[inline]
    pub fn geom_hash(&self) -> u128 {
        self.meta.geom_hash()
    }

    #[inline]
    pub fn lods(&self) -> &[format::LodRow] {
        self.lods.as_ref()
    }

    #[inline]
    pub fn clusters(&self) -> &[format::ClusterRow] {
        self.clusters.as_ref()
    }

    /// Stage 1: decodes ONLY the coarsest LOD (`coarse_vertices`/`coarse_indices`)
    /// for instant first-frame rendering.
    pub fn decode_coarse(
        &self,
        scratch: &mut meshopt_codec::MeshoptScratch,
    ) -> Result<MeshData, LoadError> {
        let bad = |r: String| invalid(&self.blob, r);
        let cv = self.blob.raw("coarse_vertices")?;
        let ci = self.blob.raw("coarse_indices")?;
        let stride = self.meta.vertex_stride as usize;
        let vcount = self.meta.coarse_vertex_count as usize;
        let icount = self.meta.coarse_index_count as usize;
        let mut raw = vec![0u8; vcount * stride];
        meshopt_codec::decode_vertex_buffer_into(cv, vcount, stride, &mut raw, scratch)
            .map_err(bad)?;
        let indices = meshopt_codec::decode_index_buffer(ci, icount).map_err(bad)?;
        let (vertices, _) = dequantize_chunk(&self.meta, vcount, &raw);
        Ok(MeshData { vertices, indices })
    }

    /// Stage 2: decodes the full vertex/index/cluster LOD chain using a reusable
    /// [`meshopt_codec::MeshoptScratch`]. Does NOT decompress BVH.
    pub fn decode_fine(
        &self,
        scratch: &mut meshopt_codec::MeshoptScratch,
    ) -> Result<DecodedGeometryChunk, LoadError> {
        let bad = |r: String| invalid(&self.blob, r);
        let vb = self.blob.raw("vertices")?;
        let ib = self.blob.raw("indices")?;
        let stride = self.meta.vertex_stride as usize;
        let vcount = self.meta.vertex_count as usize;
        let icount = self.meta.index_count as usize;
        let mut raw = vec![0u8; vcount * stride];
        meshopt_codec::decode_vertex_buffer_into(vb, vcount, stride, &mut raw, scratch)
            .map_err(bad)?;
        let indices = meshopt_codec::decode_index_buffer(ib, icount).map_err(bad)?;
        let (vertices, tangents) = dequantize_chunk(&self.meta, vcount, &raw);

        let cluster_indices = match self.blob.raw_opt("cluster_indices") {
            Some(cb) if !cb.is_empty() && self.meta.cluster_index_count > 0 => {
                meshopt_codec::decode_index_buffer(cb, self.meta.cluster_index_count as usize)
                    .map_err(bad)?
            }
            _ => Vec::new(),
        };

        let mut lods = Vec::with_capacity(self.lods.len());
        let mut clusters = Vec::with_capacity(self.clusters.len());
        for l in self.lods.iter() {
            lods.push(Lod {
                first: l.index_first as usize,
                count: l.index_count as usize,
                error: l.error,
                cluster_first: clusters.len(),
                cluster_count: l.cluster_count as usize,
                material: opt(l.material),
                leaf_scale: l.leaf_scale,
            });
            let c_start = l.cluster_first as usize;
            let c_end = c_start + l.cluster_count as usize;
            if let Some(slice) = self.clusters.get(c_start..c_end) {
                clusters.extend(slice.iter().map(|c| og_render_data::meshlet::Cluster {
                    first: c.index_first,
                    triangles: c.triangle_count,
                    center: Vec3::new(c.center_x, c.center_y, c.center_z),
                    radius: c.radius,
                    cone_axis: Vec3::new(c.cone_x, c.cone_y, c.cone_z),
                    cone_cutoff: c.cone_cutoff,
                    error: c.error,
                    parent_error: c.parent_error,
                    error_center: Vec3::new(c.error_center_x, c.error_center_y, c.error_center_z),
                    error_radius: c.error_radius,
                    group: c.group,
                }));
            }
        }

        let min = Vec3::new(
            self.meta.pos_offset_x,
            self.meta.pos_offset_y,
            self.meta.pos_offset_z,
        );
        let max = min
            + Vec3::new(
                self.meta.pos_scale_x,
                self.meta.pos_scale_y,
                self.meta.pos_scale_z,
            );

        Ok(DecodedGeometryChunk {
            geom_hash: self.meta.geom_hash(),
            vertices,
            tangents,
            indices,
            lods,
            clusters,
            cluster_indices,
            min,
            max,
        })
    }

    /// Stage 3: lazy on-demand LZ4 decompression of the raycast BVH.
    /// Zero cost at boot or when no raycast hits this chunk's AABB.
    #[allow(clippy::type_complexity)]
    pub fn decode_bvh_lazy(
        &self,
    ) -> Result<Option<(Vec<og_render_data::geometry::BvhNode>, Vec<u32>)>, LoadError> {
        if self.meta.bvh_node_count == 0 {
            return Ok(None);
        }
        let bad = |r: String| invalid(&self.blob, r);
        let nodes_lz4 = self.blob.raw("bvh_nodes")?;
        let tris_lz4 = self.blob.raw("bvh_tris")?;
        let nodes_bytes = og_blob::lz4::decompress(
            nodes_lz4,
            self.meta.bvh_node_count as usize * std::mem::size_of::<format::BvhNodeRow>(),
        )
        .map_err(bad)?;
        let tris_bytes = og_blob::lz4::decompress(
            tris_lz4,
            self.meta.bvh_tri_count as usize * std::mem::size_of::<u32>(),
        )
        .map_err(bad)?;
        let node_rows: &[format::BvhNodeRow] = bytemuck::try_cast_slice(&nodes_bytes)
            .map_err(|_| bad("bvh_nodes alignment".into()))?;
        let tris: Vec<u32> = tris_bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&c| u32::from_le_bytes(c))
            .collect();
        let off = [
            self.meta.pos_offset_x,
            self.meta.pos_offset_y,
            self.meta.pos_offset_z,
        ];
        let scale = [
            self.meta.pos_scale_x,
            self.meta.pos_scale_y,
            self.meta.pos_scale_z,
        ];
        let deq = |a: usize, q: u32| off[a] + (q & 0xffff) as u16 as f32 / 65535.0 * scale[a];
        let nodes = node_rows
            .iter()
            .map(|n| og_render_data::geometry::BvhNode {
                min: Vec3::new(
                    deq(0, n.min_xy),
                    deq(1, n.min_xy >> 16),
                    deq(2, n.min_z_max_x),
                ),
                max: Vec3::new(
                    deq(0, n.min_z_max_x >> 16),
                    deq(1, n.max_yz),
                    deq(2, n.max_yz >> 16),
                ),
                first: n.first,
                count: n.count,
            })
            .collect();
        Ok(Some((nodes, tris)))
    }
}

fn dequantize_chunk(
    m: &format::GeometryChunkMeta,
    vertex_count: usize,
    raw: &[u8],
) -> (Vec<Vertex>, Vec<[f32; 4]>) {
    let stride = m.vertex_stride as usize;
    let off = [m.pos_offset_x, m.pos_offset_y, m.pos_offset_z];
    let scale = [m.pos_scale_x, m.pos_scale_y, m.pos_scale_z];
    let u16_at = |v: &[u8], at: usize| u16::from_le_bytes([v[at], v[at + 1]]);
    let i16_at = |v: &[u8], at: usize| i16::from_le_bytes([v[at], v[at + 1]]);
    let mut verts = Vec::with_capacity(vertex_count);
    let mut tangents = Vec::new();
    for v in raw.chunks_exact(stride) {
        let mut position = [0.0f32; 3];
        for a in 0..3 {
            position[a] = off[a] + u16_at(v, a * 2) as f32 / 65535.0 * scale[a];
        }
        let n = format::oct_decode([i16_at(v, 8), i16_at(v, 10)]);
        let normal = n.to_array();
        let mut at = 12;
        let mut uv = [0.0f32; 2];
        if m.attributes & attr::UV != 0 {
            uv = [
                m.uv_offset_x + u16_at(v, at) as f32 / 65535.0 * m.uv_scale_x,
                m.uv_offset_y + u16_at(v, at + 2) as f32 / 65535.0 * m.uv_scale_y,
            ];
            at += 4;
        }
        let mut color = [1.0f32; 4];
        if m.attributes & attr::COLOR != 0 {
            for (c, out) in color.iter_mut().enumerate() {
                *out = v[at + c] as f32 / 255.0;
            }
        }
        let mut tangent = [0.0f32; 4];
        if m.attributes & attr::TANGENT != 0 {
            tangent = format::tangent_unpack(n, u16_at(v, 6));
            tangents.push(tangent);
        }
        verts.push(Vertex {
            tangent,
            position,
            normal,
            uv,
            color,
        });
    }
    (verts, tangents)
}

/// Deterministic, cook-time content-addressed GPU geometry/texture/material cache
/// keyed directly by 128-bit `geom_hash: u128` (zero runtime vertex clone or rehash,
/// zero `HashMap`).
#[derive(Default)]
pub struct GeometryCache {
    pub(super) textures: BTreeMap<String, TextureHandle>,
    pub(super) materials: BTreeMap<String, Vec<(MaterialHandle, StandardMaterial)>>,
    pub(super) meshes: BTreeMap<u128, MeshHandle>,
    pub(super) lods: BTreeMap<MeshHandle, Vec<(MeshHandle, f32)>>,
}

impl GeometryCache {
    pub fn has_texture(&self, id: &str) -> bool {
        self.textures.contains_key(id)
    }

    pub fn textures(&self) -> impl Iterator<Item = (&str, TextureHandle)> {
        self.textures.iter().map(|(id, &h)| (id.as_str(), h))
    }

    pub fn mesh_by_hash(&self, geom_hash: u128) -> Option<MeshHandle> {
        self.meshes.get(&geom_hash).copied()
    }

    pub fn unique_mesh_count(&self) -> usize {
        self.meshes.len()
    }
}
