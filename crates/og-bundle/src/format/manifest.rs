//! Cooked bundle manifest (`cooked/bundle.ogb`, `og.BundleManifest`):
//! fixed-size `Pod` tables + zero-copy relative pointers (`StrRef`, `OptStrRef`,
//! `SliceRef`) so both Rust (`og-bundle`) and TypeScript (`DataView`) read
//! manifests directly without text parsing or regexes.

use og_blob::{OptStrRef, SliceRef, StrRef};
use og_core::hash::StableHasher;

/// Helper to derive a deterministic row type hash from a name and byte stride.
const fn fnv1a_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    h
}

pub const fn table_hash(tag: &str, stride: usize) -> u64 {
    let h = fnv1a_bytes(0xcbf2_9ce4_8422_2325, tag.as_bytes());
    fnv1a_bytes(h, &(stride as u64).to_le_bytes())
}

#[inline]
pub const fn split_u64(v: u64) -> (u32, u32) {
    (v as u32, (v >> 32) as u32)
}

#[inline]
pub const fn join_u64(lo: u32, hi: u32) -> u64 {
    (lo as u64) | ((hi as u64) << 32)
}

/// Root metadata row of `bundle.ogb` (`meta` section, 1 row, 64 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BundleManifestMeta {
    pub cooker: StrRef,
    /// `0` = 3D (`3d`), `1` = 2D (`2d`).
    pub profile: u32,
    pub flags: u32,
    pub modules: SliceRef,
    pub preload: SliceRef,
    pub options: SliceRef,
    pub lightmaps: SliceRef,
    pub requires: SliceRef,
    pub motion: SliceRef,
}
const _: () = assert!(std::mem::size_of::<BundleManifestMeta>() == 64);

/// One cooked source asset (`assets` section, 56 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ManifestAssetRow {
    pub source: StrRef,
    pub kind: StrRef,
    pub source_hash_lo: u32,
    pub source_hash_hi: u32,
    pub source_bytes_lo: u32,
    pub source_bytes_hi: u32,
    pub modules: SliceRef,
    pub dependencies: SliceRef,
    pub outputs: SliceRef,
}
const _: () = assert!(std::mem::size_of::<ManifestAssetRow>() == 56);

/// One cooked output blob (`outputs` section, 64 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ManifestOutputRow {
    pub id: StrRef,
    pub ty: StrRef,
    pub file: StrRef,
    pub integrity: StrRef,
    pub group: OptStrRef,
    pub stamp_lo: u32,
    pub stamp_hi: u32,
    pub hash_lo: u32,
    pub hash_hi: u32,
    pub bytes_lo: u32,
    pub bytes_hi: u32,
}
const _: () = assert!(std::mem::size_of::<ManifestOutputRow>() == 64);

/// Streaming trigger kind codes in [`ManifestStreamRow::trigger_kind`].
pub mod trigger_kind {
    pub const MANUAL: u32 = 0;
    pub const DISTANCE: u32 = 1;
    pub const VOLUME: u32 = 2;
    pub const CELL: u32 = 3;
}

/// One streaming group (`streams` section, 112 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ManifestStreamRow {
    pub name: StrRef,
    pub scene: StrRef,
    pub file: StrRef,
    pub integrity: StrRef,
    pub trigger_volume: StrRef,
    pub trigger_kind: u32,
    pub priority: i32,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub anchor_z: f32,
    pub radius: f32,
    pub unload: f32,
    pub reserved: u32,
    pub bytes_lo: u32,
    pub bytes_hi: u32,
    pub hash_lo: u32,
    pub hash_hi: u32,
    pub memory_lo: u32,
    pub memory_hi: u32,
    pub assets: SliceRef,
    pub sounds: SliceRef,
}
const _: () = assert!(std::mem::size_of::<ManifestStreamRow>() == 112);

/// One sound summary inside a streaming pack (`stream_sounds` section, 24 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct StreamSoundRow {
    pub id: StrRef,
    pub sample_rate: u32,
    pub channels: u32,
    pub frames_lo: u32,
    pub frames_hi: u32,
}
const _: () = assert!(std::mem::size_of::<StreamSoundRow>() == 24);

/// One referenced file (`requires` / `motion`, `files` section, 32 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ManifestFileRow {
    pub file: StrRef,
    pub integrity: StrRef,
    pub bytes_lo: u32,
    pub bytes_hi: u32,
    pub hash_lo: u32,
    pub hash_hi: u32,
}
const _: () = assert!(std::mem::size_of::<ManifestFileRow>() == 32);

/// One key-value string pair (`options` / `lightmaps`, `kv` section, 16 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct KeyValueRow {
    pub key: StrRef,
    pub value: StrRef,
}
const _: () = assert!(std::mem::size_of::<KeyValueRow>() == 16);

pub const META_HASH: u64 = table_hash("og.BundleManifestMeta:v1", 64);
pub const ASSET_HASH: u64 = table_hash("og.ManifestAssetRow:v1", 56);
pub const OUTPUT_HASH: u64 = table_hash("og.ManifestOutputRow:v1", 64);
pub const STREAM_HASH: u64 = table_hash("og.ManifestStreamRow:v1", 112);
pub const STREAM_SOUND_HASH: u64 = table_hash("og.StreamSoundRow:v1", 24);
pub const FILE_HASH: u64 = table_hash("og.ManifestFileRow:v1", 32);
pub const KV_HASH: u64 = table_hash("og.KeyValueRow:v1", 16);
pub const STR_REF_HASH: u64 = table_hash("og.StrRef:v1", 8);

/// The bundle manifest blob (`cooked/bundle.ogb`, `og.BundleManifest`).
pub struct BundleManifest;

impl BundleManifest {
    pub const NAME: &'static str = "og.BundleManifest";

    pub fn type_hash() -> u64 {
        let mut h = StableHasher::new();
        for x in [
            META_HASH,
            ASSET_HASH,
            OUTPUT_HASH,
            STREAM_HASH,
            STREAM_SOUND_HASH,
            FILE_HASH,
            KV_HASH,
            STR_REF_HASH,
        ] {
            h.write_u64(x);
        }
        h.finish()
    }
}
