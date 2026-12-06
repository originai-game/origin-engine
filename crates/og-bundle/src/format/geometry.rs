//! Content-addressed geometry chunks (`cooked/_geom/<blake3>.ogb`, `og.GeometryChunk`)
//! and zero-copy primitive references (`GeometryRefRow`) for cook-time geometry
//! deduplication and staged progressive decoding (coarse -> fine -> lazy LZ4 BVH).

use super::*;

/// Asset ID prefix for content-addressed geometry chunks.
pub const GEOMETRY_CHUNK_PREFIX: &str = "_geom/";

/// Formats the canonical asset ID `_geom/<32 lowercase hex>` for a 128-bit
/// geometry content hash.
pub fn geometry_chunk_id(hash: &[u8; 16]) -> String {
    let mut s = String::with_capacity(GEOMETRY_CHUNK_PREFIX.len() + 32);
    s.push_str(GEOMETRY_CHUNK_PREFIX);
    for b in hash {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

/// Whether `id` names a content-addressed geometry chunk.
pub fn is_geometry_chunk(id: &str) -> bool {
    id.starts_with(GEOMETRY_CHUNK_PREFIX)
}

/// Packs 16 little-endian hash bytes into four `u32` words.
#[inline]
pub const fn geom_hash_words(hash: &[u8; 16]) -> [u32; 4] {
    [
        u32::from_le_bytes([hash[0], hash[1], hash[2], hash[3]]),
        u32::from_le_bytes([hash[4], hash[5], hash[6], hash[7]]),
        u32::from_le_bytes([hash[8], hash[9], hash[10], hash[11]]),
        u32::from_le_bytes([hash[12], hash[13], hash[14], hash[15]]),
    ]
}

/// Joins four `u32` words into a 128-bit runtime `GeometryCache` key.
#[inline]
pub const fn geom_hash_u128(words: [u32; 4]) -> u128 {
    (words[0] as u128)
        | ((words[1] as u128) << 32)
        | ((words[2] as u128) << 64)
        | ((words[3] as u128) << 96)
}

/// Converts a 16-byte hash directly into a 128-bit runtime cache key.
#[inline]
pub const fn geom_hash_bytes_to_u128(hash: &[u8; 16]) -> u128 {
    u128::from_le_bytes(*hash)
}

/// Converts a 128-bit cache key back into 16 little-endian bytes.
#[inline]
pub const fn geom_hash_u128_to_bytes(key: u128) -> [u8; 16] {
    key.to_le_bytes()
}

/// [`GeometryRefRow::flags`] bits.
pub mod geom_ref_flag {
    pub const HAS_FOLIAGE: u32 = 1 << 0;
    pub const HAS_COLLIDER: u32 = 1 << 1;
    pub const HAS_BVH: u32 = 1 << 2;
}

row!(
    /// Zero-copy reference from a model primitive to a content-addressed
    /// `og.GeometryChunk` (32 bytes Pod).
    GeometryRefRow, "og.ModelGeometryRef" {
        /// Chunk ID in the model's `strings` section (`_geom/<hex32>`).
        chunk_id_offset: u32,
        chunk_id_len: u32,
        /// 128-bit stable geometry content hash (direct key for runtime
        /// `GeometryCache`, eliminating runtime vertex clone + rehash).
        geom_hash_0: u32,
        geom_hash_1: u32,
        geom_hash_2: u32,
        geom_hash_3: u32,
        material: u32,
        flags: u32,
    }
);
const _: () = assert!(std::mem::size_of::<GeometryRefRow>() == 32);

impl GeometryRefRow {
    #[inline]
    pub const fn geom_hash(&self) -> u128 {
        geom_hash_u128([
            self.geom_hash_0,
            self.geom_hash_1,
            self.geom_hash_2,
            self.geom_hash_3,
        ])
    }
}

row!(
    /// Root metadata of a content-addressed `og.GeometryChunk` blob.
    ///
    /// Section layout for staged progressive decoding:
    /// - `meta`: `GeometryChunkMeta` (zero-copy view)
    /// - `lods`: `LodRow[]` (zero-copy view)
    /// - `clusters`: `ClusterRow[]` (optional, zero-copy view)
    /// - `coarse_vertices` / `coarse_indices`: Stage 1 fast-boot coarsest LOD (meshopt)
    /// - `vertices` / `indices` / `cluster_indices`: Stage 2 full LOD chain (meshopt)
    /// - `foliage`: optional foliage stream (meshopt)
    /// - `bvh_nodes` / `bvh_tris`: Stage 3 lazy LZ4 raycast BVH (0 boot cost)
    GeometryChunkMeta, "og.GeometryChunk" {
        geom_hash_0: u32,
        geom_hash_1: u32,
        geom_hash_2: u32,
        geom_hash_3: u32,
        attributes: u32,
        vertex_count: u32,
        vertex_stride: u32,
        index_count: u32,
        cluster_index_count: u32,
        lod_count: u32,
        coarsest_lod: u32,
        coarse_vertex_count: u32,
        coarse_index_count: u32,
        cluster_count: u32,
        bvh_node_count: u32,
        bvh_tri_count: u32,
        pos_offset_x: f32,
        pos_offset_y: f32,
        pos_offset_z: f32,
        pos_scale_x: f32,
        pos_scale_y: f32,
        pos_scale_z: f32,
        uv_offset_x: f32,
        uv_offset_y: f32,
        uv_scale_x: f32,
        uv_scale_y: f32,
    }
);

impl GeometryChunkMeta {
    #[inline]
    pub const fn geom_hash(&self) -> u128 {
        geom_hash_u128([
            self.geom_hash_0,
            self.geom_hash_1,
            self.geom_hash_2,
            self.geom_hash_3,
        ])
    }
}

/// Content-addressed geometry chunk blob (`cooked/_geom/<blake3>.ogb`).
pub struct GeometryChunk;
impl BlobKind for GeometryChunk {
    const NAME: &'static str = "og.GeometryChunk";
    fn schemas() -> Vec<Schema> {
        vec![
            GeometryChunkMeta::schema(),
            LodRow::schema(),
            ClusterRow::schema(),
            BvhNodeRow::schema(),
        ]
    }
}
