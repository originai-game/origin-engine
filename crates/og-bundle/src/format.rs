//! The cooked asset blobs: what each `.ogb` holds, shared by the cook (which
//! writes them) and the runtime loaders (which read them).
//!
//! Every blob's root is a reflected struct in its `meta` section (packed
//! bytes, `og_core::reflect::Layout`); every table is rows of a reflected
//! struct made only of 4-byte scalars, so a row's packed layout equals its
//! `#[repr(C)]` layout and a table can be viewed in place. The blob header's type hash covers the root and row schemas: a changed layout changes the hash and stale blobs are refused.
//!
//! Models keep a second meshopt index stream, `cluster_indices`, for
//! drawing LOD 0, the simulation mesh, without changing its triangle or
//! vertex order; the coarser levels are stored once, in `indices`, in
//! cluster order. A project cooked with `cook { clusters false }` has
//! neither it nor clusters.
//!
//! | blob | root | sections |
//! |---|---|---|
//! | model (`og.Model`) | [`ModelMeta`] | `primitives` [`PrimitiveRow`], `lods` [`LodRow`], `clusters` [`ClusterRow`] (each level's meshlets), `meshes` [`MeshRow`], `materials` [`MaterialRow`], `textures` [`TextureRefRow`], `nodes` [`NodeRow`], `scenes` [`SceneRow`], `roots` (u32 node indices), `strings`, `vertices`, `indices`, `bvh_nodes` ([`BvhNodeRow`] rows, zlib) and `bvh_tris` (u32, zlib): each primitive's raycast BVH, og-render's `Bvh`, unless `raycast false`; `colliders` (optional, `collider true|convex|vhacd`: the primitive count, each one's u32 offset and length after the header, then og-physics' hash-validated `bake_collider` bytes over LOD 0); `lights` [`LightRow`] (`KHR_lights_punctual`), `instances` [`InstanceRow`] (`EXT_mesh_gpu_instancing`), `variants` [`VariantRow`] and `variant_mappings` [`VariantMappingRow`] (`KHR_materials_variants`); `impostors` (optional, `impostor true`) [`ImpostorRow`] and `impostor_materials` (optional) [`ImpostorMaterialRow`]; `skin_binds` (optional) [`NodeBindRow`]; `shape` (optional: a model with triangles) [`ShapeRow`]; `coats` (optional: a model with hair) [`CoatRow`] and `coat_data` (f32); `foliage_rows` (optional) [`FoliageRow`] and `foliage` (their meshopt streams) |
//! | texture (`og.Texture`; a PNG, JPEG, KTX2, WebP, TGA, PSD or DDS source, a glTF's image, a texture array's layer) | [`TextureMeta`] | `ktx2` (a KTX2 file); `mips` (a streamed tail's whole chain), `orientation` (its source's EXIF orientation, a u32 2 to 8, the texels as stored; absent: upright) |
//! | texture array (`og.TextureArray`, a `file['texture-array']` declaration) | [`TextureArrayMeta`] | `layers` [`ArrayLayerRow`] (each layer's `og.Texture` id, `<id>#layer<n>`), `strings` |
//! | video (`og.Video`, a `file.video` TS declaration cooked by ffmpeg) | [`VideoMeta`] | none: a clip's frames are the texture array `<id>#frames`, a stream's the `og.VideoStream` `<id>#stream` with its poster `<id>#poster`; its sound `<id>#audio` |
//! | video stream (`og.VideoStream`, `<id>#stream` of a streamed video: its index, fetched when a player first wants a frame; its renditions `<id>#stream720`, `<id>#streamhevc` and `<id>#streamh264` the same) | [`VideoStreamMeta`] | `config` (AV1's sequence header OBU, H.264's `avcC` or HEVC's `hvcC` record), `units` [`VideoUnitRow`] (each frame's place in its chunk) |
//! | video chunk (`og.VideoChunk`, `<stream id>.<n>`: a stream's frames from key frame `n · chunk_frames` on, fetched ahead of its players) | [`VideoChunkMeta`] | `data` (the AV1 temporal units, or the H.264 or HEVC samples as MP4 holds them) |
//! | sound (`og.Sound`; a `.wav`, `.mp3`, `.ogg` (Vorbis), `.flac` or `.opus`, or a procedural `file.sfx` declaration synthesised by the cook) | [`SoundMeta`] | `qoa` (`codec` QOA: a QOA file; of a sound cooked in chunks, the header and the first chunk's frames) or `opus` (`codec` Opus: an Opus sound, `crate::opus`) |
//! | sound chunk (`og.SoundChunk`, `<id>#chunk<n>` of a sound cooked in chunks) | [`SoundChunkMeta`] | `qoa` (the chunk's QOA frames) |
//! | font (`og.Font`) | [`FontMeta`] | `glyphs` [`GlyphRow`], `kerning` [`KernRow`] (both empty but an icon set's), `file` (the font file, whole), `pixel` (a pixel font's grid); an icon set: `atlas.<n>` (KTX2 RGBA8, zlib) and `names` |
//! | scene (`og.Scene`) | [`SceneMeta`] | `entities` [`EntityRow`], `refs` [`RefRow`], `components` [`ComponentRow`], `strings`, per component `c.<Type>` rows and `s.<Type>` its schema JSON; when an entity was placed from a prefab, `prefabs` [`PrefabRow`] and `prefab_refs` [`RefRow`]; when one places a sub-scene, `subscenes` [`SubsceneRow`] and `subscene_refs` [`RefRow`]; outside a publish cook, `lines` [`SceneLineRow`]. A prefab (`file.prefab`) cooks to one too, flattened |
//! | colour LUT (`og.Lut`, a `.cube`) | [`LutMeta`] | `rgba` (size³ RGBA8, red fastest) |
//! | particle emitter (`og.ParticleEmitter`, a `file.particles` declaration) | [`EmitterMeta`] | `text` (the validated emitter file) |
//! | effect material (`og.EffectMaterial`, a `file.effect` declaration) | [`EffectMeta`] | `text` (the validated effect file) |
//! | composed effect (`og.Vfx`, a `file.vfx` declaration) | [`VfxMeta`] | `text` (the validated vfx file) |
//! | UI style pack (`og.UiPack`, checked TS pack/theme) | [`PackMeta`] | `data` (native fields with canonical resource IDs) |
//! | material shader (`og.MaterialShader`, TS `file.shader`) | [`ShaderMeta`] | `code` (WGSL), `names` (UTF-8), `params` ([`ShaderParamRow`]) |
//! | custom post pass (`og.PostPass`, TS `file.post`) | [`PostMeta`] | `code`, `names`, `params` ([`ShaderParamRow`]) |
//! | UI material (`og.UiMaterialShader`, TS `file['ui-material']`) | [`UiMaterialMeta`] | `code`, `names`, `params` ([`ShaderParamRow`]) |
//! | 2D rig (`og.Skeleton2D`) | [`Rig2DMeta`] | `data` (validated native bones, attachments, constraints, clips, skins and child armatures) |
//! | flipbook sheet (`og.Flipbook`) | [`FlipbookMeta`] | `sheet` (native texture ID, dimensions, frames, clips, durations and events) |
//! | fracture (`og.Fracture`, a model's `#fracture`: a model with a `fracture` block) | [`FractureMeta`] | `asset` (`og_physics_data::fracture::FractureAsset::to_bytes`: the chunks, their hierarchy, the support graph's bonds and the anchors) |
//! | HLOD (`og.Hlod`, a scene's `#hlod`: a scene with an `hlod` block) | [`HlodMeta`] | `nodes` [`HlodNodeRow`] (the tree, depth first; node `n`'s proxy is the model `<scene>#hlod-<n>`), `members` [`HlodMemberRow`] (the model entities the proxies stand in for, and where each stood), `cells` [`HlodCellRow`] (the cells' sub-scene roots a node over cells stands in for) |
//! | animation (`og.Animation`, a glTF's `#anim`) | [`AnimMeta`] | `nodes` [`NodeRow`], `hidden` (u32 node indices hidden at rest, ascending), `human_bones` [`HumanBoneRow`], `constraints` [`NodeConstraintRow`], `follows` [`FollowRow`], `joint_shapes` [`JointShapesRow`], `shape_samples` (3 f32 per sample), `skins` [`SkinRow`], `joints` (u32 node indices), `inverse_binds` (16 f32 per joint, column-major), `clips` [`ClipRow`], `placements` (one [`ClipPlacement`] per clip), `channels` [`ChannelRow`], `samples` (f32), `packed` (u16: quantised keys, og-anim's `cooked::anim_codec`), `events` [`EventRow`], `skin_streams` [`SkinStreamRow`], `skin_data` (meshopt streams), `morphs` [`MorphRow`], `targets` [`TargetRow`], `morph_data` (meshopt streams of the moved vertices' deltas and indices), `strings` |
//! | tileset (`og.Tileset`, checked TS) | [`TilesetMeta`] | `data` (native grid, collision, animation and terrain fields) |
//! | tilemap (`og.Tilemap`, checked TS, a Tiled `.tmj`, an LDtk `.ldtk`) | [`TilemapMeta`] | `layers` [`MapLayerRow`], `cells` (u32 per cell, layer after layer), `objects` [`MapObjectRow`], `props` [`MapPropRow`], `tilesets` [`MapTilesetRow`], `embedded` (native tileset bytes), `strings`; optional `orientation` (u32 `og_tilemap::Orientation::code`, absent for orthogonal:) |
//! | behaviour (`og.Behaviour`, a `file.behaviour` declaration) | [`BehaviourMeta`] | `text` (the validated behaviour file) |
//! | dialogue (`og.Dialogue`, a `.yarn` script) | [`DialogueMeta`] | `text` (serialized engine story IR with base strings) |
//! | quest (`og.Quest`, a `file.quest` declaration) | [`QuestMeta`] | `text` (the validated quest file) |
//! | table (`og.Table`, checked `file.table`) | [`TableMeta`] | reflected `rows`, `schema`, identity/localization/relocation `info` |
//! | navmesh (`og.NavMesh`, a checked `file.navmesh` declaration) | [`NavMeshMeta`] | `tiles` [`NavTileRow`], `verts` [`NavVertRow`], `polys` [`NavPolyRow`], `bv_nodes` [`NavBvNodeRow`], `detail_verts` (f32 triples), `detail_tris` (u8 triples), `tile_layers_lz4` (LZ4-compressed per-tile eroded Recast compact heightfields) |
//! | string table (`og.Strings`) | [`StringsMeta`] | `entries` [`StringEntryRow`], ordered `fonts` [`StringFontRow`], `text` (UTF-8 locale tags, asset IDs and ICU messages, never an author document) |
//! | font pack (`og.FontPack`) | [`FontPackMeta`] | `faces`, `languages` and `segmentation` (the ICU word dictionaries it ships, each the output `<pack>#<dictionary>`) ([`FontPackStringRow`]), `coverage` ([`FontPackRangeRow`]), `strings` (UTF-8 names and IDs); `hyphenation:<language>` (a shipped hyphenation dictionary each) |
//! | word dictionary (`og.WordDictionary`, `<pack>#<dictionary>` of a font pack, file `<pack>.<dictionary>.words.ogb`: fetched after the boot) | [`WordDictionaryMeta`] | `data` (og-i18n's `segmenter` bytes) |
//! | terrain (`og.Terrain`, a `file.terrain` declaration) | [`TerrainMeta`] | `tiles` [`TerrainTileRow`] (og-render's tile pyramid), `heights` (each tile's `(tile + 3)²` u16 heights over the terrain's range, zlib), `control` (each tile's `(control + 2)²` RGBA8 texels, zlib), `layers` [`TerrainLayerRow`], `strings` (the layers' texture ids) |
//! | look (`og.Look`, checked `file.look` TS) | [`LookMeta`] | `data` (native flattened values, with the resolved chain and linear colours) |
//! | palette (`og.Palette`, a `.hex` or `.gpl` file) | [`PaletteMeta`] | `rgb` (`count` sRGB colours, 3 bytes each, in file order) |
//! | environment map (`og.EnvironmentMap`, a typed environment declaration, phase 4) | [`EnvironmentMeta`] | `texels` (og-render's `EnvironmentMapData::texels`: RGB9E5 u32 LE, level after level, face after face, zlib), `irradiance` [`EnvironmentShRow`] (nine order-2 harmonics of the irradiance over pi) |
//! | streaming group pack (`og.StreamPack`, `cooked/stream/<group>.ogb`, phase 3) | [`StreamPackMeta`] | `files` [`StreamFileRow`], `names` (paths under `cooked/`), `data` (the files, each 16-aligned) |

use og_core::hash::StableHasher;
use og_core::{Reflect, Schema};

/// The cook that wrote a bundle, for the manifest and the report to name.
/// No stamp reads it: a new build cooks again only the [`Area`]s whose
/// source identity moved.
pub const COOKER: &str = concat!("og-cook ", env!("CARGO_PKG_VERSION"));

/// The `KTXwriter` of every texture the cook writes: no version, so a
/// texture's bytes are the same from every build that encodes it alike.
pub const KTX_WRITER: &str = "og-cook";

pub use og_core::build_identity::{Area, identities};

/// "None" in a u32 index field.
pub const NONE: u32 = u32::MAX;

/// The blob type hash: the layout hashes of the root and row schemas, in order.
pub fn type_hash(schemas: &[Schema]) -> u64 {
    let mut h = StableHasher::new();
    for s in schemas {
        h.write_u64(s.layout_hash());
    }
    h.finish()
}

/// The layout hash a table section of `T` rows is tagged with.
pub fn row_hash<T: Reflect>() -> u64 {
    T::schema().layout_hash()
}

/// One kind of cooked blob: its root struct and the row types it uses.
pub trait BlobKind {
    /// The root schema name, also the manifest's `type` of the output.
    const NAME: &'static str;
    fn schemas() -> Vec<Schema>;
    fn type_hash() -> u64 {
        type_hash(&Self::schemas())
    }
}

/// Every kind of blob the cook writes: its manifest type name and type hash.
fn kinds() -> &'static [(&'static str, u64)] {
    macro_rules! kinds {
        ($($k:ident),* $(,)?) => {
            vec![$((<$k as BlobKind>::NAME, <$k as BlobKind>::type_hash())),*]
        };
    }
    static KINDS: std::sync::OnceLock<Vec<(&'static str, u64)>> = std::sync::OnceLock::new();
    KINDS.get_or_init(|| {
        kinds!(
            Model,
            Field,
            TextureArray,
            Video,
            VideoStream,
            VideoChunk,
            Texture,
            Sound,
            SoundChunk,
            Font,
            Scene,
            Animation,
            Lut,
            Pack,
            UiLayout,
            Shader,
            Post,
            UiMaterial,
            Emitter,
            Effect,
            Vfx,
            Tileset,
            Tilemap,
            Flipbook,
            Rig2D,
            Behaviour,
            Dialogue,
            Quest,
            Table,
            Look,
            Palette,
            NavMesh,
            Strings,
            FontPack,
            WordDictionary,
            Timeline,
            Fracture,
            Hlod,
            Lightmap,
            Terrain,
            WorldSemantics,
            InstanceSet,
            EnvironmentMap,
            StreamPack,
        )
    })
}

/// The layout-derived type hash a cooked file of manifest type `name`
/// must hold today, for every kind the cook writes. The incremental cook
/// reads a kept output's header against this, so a schema that changed
/// without an [`Area`] source change still re-cooks its blobs instead of
/// leaving files the loader refuses. `None`: not a kind the cook writes
/// (such an output is never fresh, which the first cook test shows).
pub fn expected_header(name: &str) -> Option<u64> {
    kinds()
        .iter()
        .find(|(n, ..)| *n == name)
        .map(|&(_, hash)| hash)
}

/// One hash of every [`Area`]'s source identity and every kind's type hash:
/// equal in two builds exactly when each writes and reads the same
/// cooked files. `og` hands its own to the engine's scripts and the native
/// host reports its own, so an `og` and a host library built from different
/// sources (one rebuilt, the other not) are told apart before a loader
/// refuses a blob with "holds type ...", which a re-cook
/// cannot fix: the cook's up-to-date check already holds every kept file to
/// this build's layout-derived type hashes ([`expected_header`]).
pub fn format_stamp() -> u64 {
    let mut h = StableHasher::new();
    h.write_u64(identities(&Area::ALL));
    h.write_str(manifest::BundleManifest::NAME);
    h.write_u64(manifest::BundleManifest::type_hash());
    for &(name, hash) in kinds() {
        h.write_str(name);
        h.write_u64(hash);
    }
    h.finish()
}

macro_rules! row {
    ($(#[$doc:meta])* $name:ident, $schema:literal { $($(#[$fdoc:meta])* $field:ident : $ty:ty),* $(,)? }) => {
        $(#[$doc])*
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, bytemuck::Pod, bytemuck::Zeroable)]
        #[reflect(name = $schema)]
        pub struct $name {
            $($(#[$fdoc])* pub $field: $ty,)*
        }
    };
}

pub mod manifest;
mod scene_effects;
mod world;
pub mod world_semantics;

pub use manifest::*;
pub use scene_effects::*;
pub use world::*;
pub use world_semantics::*;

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

/// Joins four `u32` words into a 128-bit runtime cache key.
#[inline]
pub const fn geom_hash_u128(words: [u32; 4]) -> u128 {
    (words[0] as u128)
        | ((words[1] as u128) << 32)
        | ((words[2] as u128) << 64)
        | ((words[3] as u128) << 96)
}

// ── model ────────────────────────────────────────────────────────────────

row!(
    /// The root of a model blob (a glTF file).
    ModelMeta, "og.Model" {
        primitive_count: u32,
        mesh_count: u32,
        material_count: u32,
        texture_count: u32,
        node_count: u32,
        scene_count: u32,
        /// The scene `og.load.gltf` instantiates by default ([`NONE`] when the file names none and has no scenes).
        default_scene: u32,
        /// The glTF's animations and skins: not in this blob, cooked into its
        /// `#anim` blob ([`AnimMeta`]) when either is present.
        skipped_animations: u32,
        skipped_skins: u32,
        /// Bounds of the default scene's vertices with node transforms applied.
        min_x: f32, min_y: f32, min_z: f32,
        max_x: f32, max_y: f32, max_z: f32,
    }
);

/// [`PrimitiveRow::attributes`] bits.
pub mod attr {
    pub const NORMAL: u32 = 1;
    pub const UV: u32 = 2;
    pub const COLOR: u32 = 4;
    /// The tangent, in the position's fourth `u16` ([`tangent_pack`]).
    pub const TANGENT: u32 = 8;
    /// Vertex stream: u32 base count, u32 base byte length, the encoded
    /// base vertices, then encoded [source vertex u32, atlas UV u16 x 2]
    /// records. Atlas UVs use [0,1], independently of the source UV range.
    pub const LOD_UV_REFS: u32 = 16;
    /// Prefix before the vertex stream (including any UV reference header):
    /// count u32, then [base vertex u32, position f32 x 3] per exception.
    pub const EXACT_POSITIONS: u32 = 32;
    /// The clusters are a directed acyclic graph, not a chain of whole
    /// levels ([`super::ClusterRow`], [`super::LodRow`]).
    pub const CLUSTER_DAG: u32 = 64;
}

/// The unit normal of an octahedral snorm pair as the vertex stream holds it.
pub fn oct_decode(q: [i16; 2]) -> glam::Vec3 {
    let snorm = |q: i16| (q as f32 / 32767.0).max(-1.0);
    let (x, y) = (snorm(q[0]), snorm(q[1]));
    let mut v = glam::Vec3::new(x, y, 1.0 - x.abs() - y.abs());
    if v.z < 0.0 {
        let (ox, oy) = (v.x, v.y);
        v.x = (1.0 - oy.abs()) * ox.signum();
        v.y = (1.0 - ox.abs()) * oy.signum();
    }
    v.normalize_or_zero()
}

/// The two axes a vertex's tangent angle is measured from: an orthonormal
/// pair across `n` (Duff et al. 2017, "Building an Orthonormal Basis,
/// Revisited"; branchless, continuous except at the sign flip).
fn tangent_axes(n: glam::Vec3) -> (glam::Vec3, glam::Vec3) {
    let sign = 1.0f32.copysign(n.z);
    let a = -1.0 / (sign + n.z);
    let b = n.x * n.y * a;
    (
        glam::Vec3::new(1.0 + sign * n.x * n.x * a, sign * b, -sign * n.x),
        glam::Vec3::new(b, sign + n.y * n.y * a, -n.y),
    )
}

/// A tangent `t` (its bitangent sign in `w`) packed against its vertex's
/// decoded normal `n` into 16 bits: the angle of `t` projected across `n`
/// from [`tangent_axes`], 15 bits, and the sign in the top bit. The
/// renderer projects the tangent across the normal anyway, so only the
/// projection is kept (about 0.011° a step, finer than any 8-bit normal
/// map resolves).
pub fn tangent_pack(n: glam::Vec3, t: [f32; 4]) -> u16 {
    let (a, b) = tangent_axes(n);
    let v = glam::Vec3::new(t[0], t[1], t[2]);
    let angle = og_core::math::atan2(v.dot(b), v.dot(a));
    let step = (angle / std::f32::consts::TAU * 32768.0).round() as i32;
    step.rem_euclid(32768) as u16 | if t[3] < 0.0 { 0x8000 } else { 0 }
}

/// The unit tangent and bitangent sign [`tangent_pack`] packed.
pub fn tangent_unpack(n: glam::Vec3, q: u16) -> [f32; 4] {
    let (a, b) = tangent_axes(n);
    let angle = (q & 0x7fff) as f32 / 32768.0 * std::f32::consts::TAU;
    let (s, c) = og_core::math::sin_cos(angle);
    let t = (a * c + b * s).normalize_or_zero();
    [t.x, t.y, t.z, if q & 0x8000 != 0 { -1.0 } else { 1.0 }]
}

row!(
    /// One glTF mesh primitive: a meshopt-encoded vertex stream and index
    /// buffer holding every LOD. The vertex stream is, per vertex and in this
    /// order: position `u16 x 3` (unorm over the bounds) and the tangent
    /// `u16` ([`tangent_pack`] against the decoded normal; zero without
    /// one), normal `i16 x 2` (snorm octahedral), then when present uv `u16
    /// x 2` (unorm over the uv range) and colour `u8 x 4` (unorm).
    PrimitiveRow, "og.ModelPrimitive" {
        material: u32,
        attributes: u32,
        vertex_count: u32,
        vertex_stride: u32,
        /// Byte range of the encoded vertex stream in `vertices`.
        vertex_offset: u32,
        vertex_size: u32,
        /// Byte range of the encoded indices in `indices`, and the decoded count (all LODs).
        index_offset: u32,
        index_size: u32,
        index_count: u32,
        /// LOD 0's triangles in draw-cluster order, meshopt-encoded in
        /// `cluster_indices` (decoded count LOD 0's). `indices` keeps LOD 0
        /// in its simulation order and holds the coarser levels, which
        /// nothing simulates, in cluster order already. Size 0, and no
        /// clusters, when cooked without them (`cook { clusters false }`).
        cluster_index_offset: u32,
        cluster_index_size: u32,
        lod_first: u32,
        lod_count: u32,
        /// Dequantisation: `p = offset + q / 65535 * scale` (also the exact local bounds' minimum and size).
        pos_offset_x: f32, pos_offset_y: f32, pos_offset_z: f32,
        pos_scale_x: f32, pos_scale_y: f32, pos_scale_z: f32,
        uv_offset_x: f32, uv_offset_y: f32,
        uv_scale_x: f32, uv_scale_y: f32,
        /// The raycast BVH over LOD 0 (og.render.raycast): a range of
        /// `bvh_nodes` and one of `bvh_tris` (counts 0: none was cooked,
        /// `raycast false`; the runtime builds it at the first raycast).
        bvh_node_first: u32,
        bvh_node_count: u32,
        bvh_tri_first: u32,
        bvh_tri_count: u32,
        /// 128-bit cook-time geometry content hash (direct key for runtime
        /// `GeometryCache` and content-addressed `_geom/<hash>` deduplication).
        geom_hash_0: u32,
        geom_hash_1: u32,
        geom_hash_2: u32,
        geom_hash_3: u32,
    }
);

row!(
    /// One node of a primitive's raycast BVH (og-render's `BvhNode`), depth
    /// first. Its bounds are quantised on the primitive's own position grid
    /// (`pos_offset` + q / 65535 * `pos_scale`), on which every decoded
    /// vertex lies, so they decode to exactly the bounds a build over the
    /// decoded mesh computes: `min_xy` packs min x (low 16 bits) and min y,
    /// `min_z_max_x` min z and max x, `max_yz` max y and max z. `first` and
    /// `count`: a leaf's range of the primitive's `bvh_tris` (relative to
    /// its first), or (`count` 0) the right child's index in the
    /// primitive's nodes.
    BvhNodeRow, "og.ModelBvhNode" {
        min_xy: u32,
        min_z_max_x: u32,
        max_yz: u32,
        first: u32,
        count: u32,
    }
);

row!(
    /// One level of detail: a range of a primitive's decoded indices.
    ///
    /// With `attr::CLUSTER_DAG` the rows after the first split the coarser
    /// clusters by the round that made them, each with its indices, and
    /// `error` is where the primitive is cut as a whole for a device
    /// without the meshlet path: the clusters of any row with an error no
    /// larger and a parent's that is.
    LodRow, "og.ModelLod" {
        index_first: u32,
        index_count: u32,
        /// The level's largest distance from the full mesh, both ways, in
        /// the model's units (0 for LOD 0): og-render's `lod` draws the
        /// level while it projects to less than a pixel.
        error: f32,
        /// The level's clusters: a range of `clusters`, which together
        /// cover its index range in order (og-render's `meshlet`).
        cluster_first: u32,
        cluster_count: u32,
        /// The reparameterised level's material; NONE keeps the
        /// primitive's material and source UVs.
        material: u32,
        /// How much larger a thinned level of leaf cards draws each leaf
        /// about its anchor (the foliage stream's): 1 draws the vertices
        /// where they are. A thinned level indexes the full mesh's own
        /// vertices and keeps fewer leaves, each this much larger.
        leaf_scale: f32,
    }
);

row!(
    /// One cluster (meshlet) of a level: at most
    /// `og_render_data::meshlet::CLUSTER_TRIANGLES` triangles, a contiguous
    /// range of the primitive's decoded cluster indices, with its bounding
    /// sphere and normal cone in the model's units (meshoptimizer's
    /// `meshopt_computeMeshletBounds`). The GPU culls each cluster on its
    /// own: the sphere against the frustum and the depth pyramid, the cone
    /// against the eye (every triangle faces away when
    /// `dot(normalize(center - eye), cone_axis) >= cone_cutoff + radius /
    /// distance`; a `cone_cutoff` of 1 never culls).
    ///
    /// Each part of a mesh is drawn at the detail its own place on the
    /// screen asks for: a cluster is drawn while its `error`, projected from
    /// its error sphere, stays under a pixel and its `parent_error`,
    /// projected from its parents' sphere, does not (og-render's
    /// `meshlet::selected`). With `attr::CLUSTER_DAG` the clusters are a
    /// directed acyclic graph (og-cook's `model::dag`): every cluster made
    /// by one group has the group's error and sphere, and so have the
    /// clusters it was made from as their parents', so what a view selects
    /// covers the surface once. Without it they are a chain of whole
    /// levels: every cluster of level k has the level's error (the largest
    /// of levels 0 to k), the next level's as its parents' and the
    /// primitive's bounding sphere as both. Where nothing coarser stands in
    /// for a cluster `parent_error` is `f32::MAX`. The full mesh's clusters
    /// have the primitive's bounding sphere as their own.
    ClusterRow, "og.ModelCluster" {
        index_first: u32,
        triangle_count: u32,
        center_x: f32, center_y: f32, center_z: f32,
        radius: f32,
        cone_x: f32, cone_y: f32, cone_z: f32,
        cone_cutoff: f32,
        error: f32,
        parent_error: f32,
        error_center_x: f32, error_center_y: f32, error_center_z: f32,
        error_radius: f32,
        parent_center_x: f32, parent_center_y: f32, parent_center_z: f32,
        parent_radius: f32,
        /// Its place among what an instance draws, under the full mesh's
        /// cluster count: no two clusters a view selects together share
        /// one. In a chain its index in its level.
        slot: u32,
    }
);

row!(
    /// A model's octahedral impostor (`model { impostor true }`,
    /// og-render's `impostor`): the whole model drawn as one camera-facing
    /// card from its two atlases, the last level of its chain. At most one
    /// per model (the optional `impostors` table; absent or empty: none).
    ImpostorRow, "og.ModelImpostor" {
        /// The atlases' `og.Texture` ids (in `strings`): the albedo with
        /// its coverage in alpha, and the normal (in each frame's basis)
        /// with the depth towards the viewer.
        albedo_offset: u32,
        albedo_len: u32,
        normal_offset: u32,
        normal_len: u32,
        /// Frames per side of the atlases, and pixels per frame.
        grid: u32,
        frame: u32,
        /// The sphere the frames cover, in the model's space.
        center_x: f32, center_y: f32, center_z: f32,
        radius: f32,
        /// Its error in the model's units, as `LodRow::error`: an atlas
        /// texel's size on the model, so a model draws its impostor once a
        /// texel covers less than a pixel and its mesh's coarsest level
        /// would be drawn (a chain's errors only rise: the impostor
        /// replaces the mesh levels no finer than it).
        error: f32,
        /// 1: the atlases are twice as wide, their right half the lower
        /// hemisphere's frames (`impostorBelow`, og-render's `impostor`).
        below: u32,
        /// The card's outline (og-render-data's `CardTrim`): its strips'
        /// boundary half-widths, bottom to top, and its bottom and top.
        trim_w0: f32, trim_w1: f32, trim_w2: f32, trim_w3: f32, trim_w4: f32,
        trim_y0: f32, trim_y1: f32,
    }
);

row!(
    /// A model impostor's material atlas (G5, the optional
    /// `impostor_materials` table beside `impostors`; absent: none, the
    /// cards shaded by their material's factors): its `og.Texture` id (in
    /// `strings`), each frame's texel the model's roughness in red, its
    /// translucency in green and its metallic in blue. With the optional
    /// `impostor_front` marker, metallic is zero and blue stores the
    /// nearest covered depth in the 2×2 footprint starting at this texel.
    ImpostorMaterialRow, "og.ModelImpostorMaterial" {
        material_offset: u32,
        material_len: u32,
    }
);

row!(
    /// A primitive's foliage (glTF `_OG_PIVOT` and `_OG_ANCHOR`, optional
    /// `foliage` table; absent or empty: none): its vertices' range of the
    /// `foliage` section, which holds 8 f32 per vertex (the branch pivot
    /// and stiffness, the leaf anchor and flutter, in the cooked vertex
    /// order) as one meshopt vertex stream per primitive. og-render's
    /// `meshlet::MeshFoliage` sways them on the meshlet path.
    FoliageRow, "og.ModelFoliage" {
        primitive: u32,
        /// Its stream's bytes in the `foliage` section.
        stream_offset: u32,
        stream_size: u32,
        /// Bit 0: its triangles are leaf cards (`extras.ogFoliage.leaves`).
        flags: u32,
        /// The share of its leaf cards' area its material covers (where
        /// their texture coordinates read its cut-out base colour texture,
        /// the texels at or past the cut; 1 without one): a needle card's
        /// crown is that much thinner. 1 for a primitive that is not leaf
        /// cards.
        coverage: f32,
        /// Its leaf cards' mean linear albedo over the area its material
        /// covers: vertex colour (the crown's shade the cook baked in it)
        /// × base colour factor × base colour texture where they read it.
        /// Zero for a primitive that is not leaf cards.
        albedo_r: f32,
        albedo_g: f32,
        albedo_b: f32,
        /// What moss makes of its wood's vertex colour, by their alpha on
        /// the side away from the sun (`extras.ogFoliage.moss`). Zero: none.
        moss_r: f32,
        moss_g: f32,
        moss_b: f32,
    }
);

row!(
    /// A glTF mesh: a contiguous range of primitives.
    MeshRow, "og.ModelMesh" {
        primitive_first: u32,
        primitive_count: u32,
        name_offset: u32,
        name_len: u32,
    }
);

/// [`MaterialRow::alpha_mode`] values.
pub mod alpha {
    pub const OPAQUE: u32 = 0;
    pub const MASK: u32 = 1;
    pub const BLEND: u32 = 2;
}

row!(
    /// A glTF metallic-roughness material with its physical extensions
    /// (og-render's `PhysicalExtensions`). Texture fields index the model's
    /// `textures` table ([`NONE`] when absent). The last material of every
    /// model is the default one primitives without a material use.
    /// Includes translucency and the leaf's season.
    MaterialRow, "og.ModelMaterial" {
        base_r: f32, base_g: f32, base_b: f32, base_a: f32,
        emissive_r: f32, emissive_g: f32, emissive_b: f32,
        metallic: f32,
        roughness: f32,
        normal_scale: f32,
        occlusion_strength: f32,
        alpha_mode: u32,
        alpha_cutoff: f32,
        double_sided: u32,
        base_color_texture: u32,
        metallic_roughness_texture: u32,
        normal_texture: u32,
        emissive_texture: u32,
        occlusion_texture: u32,
        name_offset: u32,
        name_len: u32,
        /// Which `KHR_materials_*` extensions the material has
        /// (`PhysicalExtensions::present` bits); the fields of the others
        /// are glTF's defaults.
        physical: u32,
        clearcoat: f32,
        clearcoat_roughness: f32,
        clearcoat_normal_scale: f32,
        sheen_r: f32, sheen_g: f32, sheen_b: f32,
        sheen_roughness: f32,
        transmission: f32,
        thickness: f32,
        /// 0: no absorption (glTF's +infinity).
        attenuation_distance: f32,
        attenuation_r: f32, attenuation_g: f32, attenuation_b: f32,
        ior: f32,
        /// `KHR_materials_specular`'s factor and colour factor.
        specular: f32,
        specular_r: f32, specular_g: f32, specular_b: f32,
        iridescence: f32,
        iridescence_ior: f32,
        iridescence_min: f32,
        iridescence_max: f32,
        anisotropy: f32,
        anisotropy_rotation: f32,
        clearcoat_texture: u32,
        clearcoat_roughness_texture: u32,
        clearcoat_normal_texture: u32,
        sheen_color_texture: u32,
        sheen_roughness_texture: u32,
        transmission_texture: u32,
        thickness_texture: u32,
        iridescence_texture: u32,
        iridescence_thickness_texture: u32,
        anisotropy_texture: u32,
        /// 1: `KHR_materials_unlit` (drawn unlit, three.js MeshBasicMaterial).
        unlit: u32,
        /// `KHR_texture_transform` of each slot that keeps its own
        /// (og-render's `UvTransform`, offset, scale and rotation in
        /// radians; identity where the cook baked the transform into its
        /// primitives' uvs): the base colour, the metallic-roughness map
        /// (with a physical material's packed maps), the normal map, the
        /// emissive map and the occlusion map.
        map_offset_x: f32, map_offset_y: f32, map_scale_x: f32, map_scale_y: f32, map_rotation: f32,
        mr_offset_x: f32, mr_offset_y: f32, mr_scale_x: f32, mr_scale_y: f32, mr_rotation: f32,
        normal_offset_x: f32, normal_offset_y: f32, normal_scale_x: f32, normal_scale_y: f32, normal_rotation: f32,
        emissive_offset_x: f32, emissive_offset_y: f32, emissive_scale_x: f32, emissive_scale_y: f32, emissive_rotation: f32,
        occlusion_offset_x: f32, occlusion_offset_y: f32, occlusion_scale_x: f32, occlusion_scale_y: f32, occlusion_rotation: f32,
        /// How much light passes through to the far side (0..1, a leaf):
        /// `KHR_materials_diffuse_transmission`'s factor, or 0.5 for a
        /// double-sided alpha-masked material (a leaf card), as the
        /// model's impostor is baked.
        translucency: f32,
        /// How a leaf follows the year (og-render-data's `LeafSeason`, the
        /// glTF material's `extras.ogFoliage`): `season` 0 evergreen to 1
        /// deciduous, the two linear colours it turns to in autumn, and
        /// the days its species runs late (negative: early); the days a flower
        /// stands (0: a leaf), and 1 for leaves that come after flowers.
        season: f32,
        autumn_r: f32, autumn_g: f32, autumn_b: f32,
        autumn2_r: f32, autumn2_g: f32, autumn2_b: f32,
        season_shift: f32,
        bloom: f32,
        after_flowers: u32,
        /// What it sheds (`LeafLitter`): how much, a leaf's length and
        /// width (m), its outline and its colour (linear).
        litter: f32, litter_length: f32, litter_width: f32,
        litter_lobes: f32, litter_lobe_depth: f32, litter_lobe_round: f32, litter_vein_angle: f32,
        litter_teeth: f32, litter_tooth_depth: f32,
        litter_widest: f32, litter_tip: f32, litter_stem: f32,
        litter_r: f32, litter_g: f32, litter_b: f32,
        /// Authored surface aging and randomized tiling (extras.ogVariation).
        grime: f32,
        grime_r: f32, grime_g: f32, grime_b: f32,
        grime_height: f32,
        stains: f32,
        scuffs: f32,
        stochastic: f32,
        snow: f32,
        /// The StandardMaterial fields glTF has no extension for
        /// (`extras.ogMaterial`, og-bundle's `SurfaceExtras`): skin, hair
        /// cards, eyes, hairs and car paint.
        subsurface: f32,
        subsurface_r: f32, subsurface_g: f32, subsurface_b: f32,
        hair: f32,
        iris_radius: f32,
        iris_depth: f32,
        min_width: f32,
        paint_detail: f32,
        car_paint: f32,
        /// 1: the roughness map's red is a leaf's optical thickness.
        leaf_depth: u32,
        /// `extras.ogMaterial.detailNormalTexture`: a fine normal map laid
        /// over the material's own, its strength and its repeats over one
        /// of that one's.
        detail_normal_texture: u32,
        detail_normal_scale: f32,
        detail_repeat: f32,
        /// `extras.ogMaterial.windowRooms`: how many rooms its panes are
        /// before, numbered in their uvs (pbr.wgsl `window_glow`); 0: it
        /// is no window's.
        window_rooms: u32,
    }
);

row!(
    /// A texture a model uses: the asset id of its own texture blob.
    TextureRefRow, "og.ModelTexture" {
        id_offset: u32,
        id_len: u32,
        /// 0 colour, 1 normal, 2 linear data ([`TextureMeta::kind`]).
        kind: u32,
    }
);

row!(
    /// A glTF node in topological order (a parent precedes its children).
    NodeRow, "og.ModelNode" {
        parent: u32,
        mesh: u32,
        /// The skin indexing this instance's joint attributes, or NONE.
        skin: u32,
        name_offset: u32,
        name_len: u32,
        tx: f32, ty: f32, tz: f32,
        rx: f32, ry: f32, rz: f32, rw: f32,
        sx: f32, sy: f32, sz: f32,
        /// 1 shown, 0 hidden at rest (glTF `KHR_node_visibility` `visible:
        /// false`), and its descendants with it.
        visible: u32,
    }
);

row!(
    /// A skinned mesh node's bind pose in model space (the optional
    /// `skin_binds` table; absent: none). glTF ignores a skinned mesh
    /// node's own transform: its vertices are placed by the joints, at
    /// rest by the first joint's rest transform times its inverse bind
    /// matrix. A model drawn without its pose (and its bounds and levels
    /// of detail) uses this instead of the node's transform, which an
    /// exporter may scale arbitrarily (an `Armature` at 0.01 over vertices
    /// in metres).
    NodeBindRow, "og.ModelNodeBind" {
        node: u32,
        tx: f32, ty: f32, tz: f32,
        rx: f32, ry: f32, rz: f32, rw: f32,
        sx: f32, sy: f32, sz: f32,
    }
);

/// Stations along a model's length in [`ShapeRow`]'s top profile.
pub const SHAPE_STATIONS: usize = 16;

row!(
    /// A model's shape facts in model space (the `shape` table, one row; a
    /// model with no triangles has none): its long axis (`forward`) and its
    /// up axis from an area-weighted principal-axis fit of the default
    /// scene's triangles, the length along forward, the centre line's
    /// middle, and the top surface's height above the centre (along up) at
    /// [`SHAPE_STATIONS`] evenly spaced stations from the back (forward's
    /// least) to the front: where a line along -up through the centre line
    /// first meets a triangle, else the slab's highest vertex.
    ShapeRow, "og.ModelShape" {
        /// Signed towards +Z (else +X) of the model's own axes.
        forward_x: f32, forward_y: f32, forward_z: f32,
        /// Of the other two axes the one nearest +Y, signed upward.
        up_x: f32, up_y: f32, up_z: f32,
        centre_x: f32, centre_y: f32, centre_z: f32,
        length: f32,
        t0: f32, t1: f32, t2: f32, t3: f32, t4: f32, t5: f32, t6: f32, t7: f32,
        t8: f32, t9: f32, t10: f32, t11: f32, t12: f32, t13: f32, t14: f32, t15: f32,
    }
);

impl ShapeRow {
    /// The top profile, back to front.
    pub fn top(&self) -> [f32; SHAPE_STATIONS] {
        [
            self.t0, self.t1, self.t2, self.t3, self.t4, self.t5, self.t6, self.t7, self.t8,
            self.t9, self.t10, self.t11, self.t12, self.t13, self.t14, self.t15,
        ]
    }
}

row!(
    /// A glTF scene: a range of the `roots` section.
    SceneRow, "og.ModelScene" {
        root_first: u32,
        root_count: u32,
        name_offset: u32,
        name_len: u32,
    }
);

/// [`LightRow::kind`] values (`KHR_lights_punctual`'s types).
pub mod light {
    pub const DIRECTIONAL: u32 = 0;
    pub const POINT: u32 = 1;
    pub const SPOT: u32 = 2;
}

row!(
    /// A `KHR_lights_punctual` light on a node (in cooked node order),
    /// shining along the node's local -Z. glTF's units: candela for point
    /// and spot lights, lux for directional ones.
    LightRow, "og.ModelLight" {
        node: u32,
        /// [`light`].
        kind: u32,
        r: f32, g: f32, b: f32,
        intensity: f32,
        /// Where it reaches zero; 0: glTF's infinite range.
        range: f32,
        /// Spot cone half-angles in radians (0 and pi / 4 otherwise).
        inner_cone: f32,
        outer_cone: f32,
        name_offset: u32,
        name_len: u32,
    }
);

row!(
    /// A coat of hair on a node, in the node's space (`OG_coats`): its scalp,
    /// the curves its hairs follow and how they are drawn. Its numbers lie in
    /// `coat_data` from `first` on: the scalp's positions (3 a vertex), its
    /// density (1), its triangles' corners (3), per curve its triangle and
    /// the shares of that one's second and third corners (3), `segments`
    /// edges a curve in its triangle's frame (3 each), then per capsule of
    /// the body under it both ends and the radius (7).
    CoatRow, "og.ModelCoat" {
        node: u32,
        material: u32,
        first: u32,
        vertices: u32,
        triangles: u32,
        curves: u32,
        segments: u32,
        capsules: u32,
        strands: u32,
        seed: u32,
        /// The longest hair and a hair's width at its root, in metres.
        length: f32,
        width: f32,
        /// How far tips gather into locks, 0..1.
        clump: f32,
    }
);

row!(
    /// One `EXT_mesh_gpu_instancing` instance of a node's mesh, in the
    /// node's space: the node draws its mesh once per row, never at its own
    /// transform alone. Rows of one node are consecutive, in its order.
    InstanceRow, "og.ModelInstance" {
        node: u32,
        tx: f32, ty: f32, tz: f32,
        rx: f32, ry: f32, rz: f32, rw: f32,
        sx: f32, sy: f32, sz: f32,
    }
);

row!(
    /// A `KHR_materials_variants` variant: its name.
    VariantRow, "og.ModelVariant" {
        name_offset: u32,
        name_len: u32,
    }
);

row!(
    /// A primitive's material under a variant (`KHR_materials_variants`
    /// mappings): a primitive without a row for a variant keeps its own.
    VariantMappingRow, "og.ModelVariantMapping" {
        primitive: u32,
        variant: u32,
        material: u32,
    }
);

/// The model blob.
pub struct Model;
impl BlobKind for Model {
    const NAME: &'static str = "og.Model";
    fn schemas() -> Vec<Schema> {
        vec![
            ModelMeta::schema(),
            PrimitiveRow::schema(),
            LodRow::schema(),
            MeshRow::schema(),
            MaterialRow::schema(),
            TextureRefRow::schema(),
            NodeRow::schema(),
            SceneRow::schema(),
            BvhNodeRow::schema(),
            LightRow::schema(),
            CoatRow::schema(),
            InstanceRow::schema(),
            VariantRow::schema(),
            VariantMappingRow::schema(),
            ClusterRow::schema(),
            ShapeRow::schema(),
        ]
    }
}

// ── texture ──────────────────────────────────────────────────────────────

/// [`TextureMeta::kind`] values.
pub mod kind {
    /// Colour (base colour, emissive, UI): UASTC, sRGB.
    pub const COLOR: u32 = 0;
    /// Tangent-space normals: UASTC, linear.
    pub const NORMAL: u32 = 1;
    /// Linear data (metallic-roughness, occlusion, masks): UASTC, linear.
    pub const LINEAR: u32 = 2;
    /// A distance-field atlas: RGBA8, linear, lossless.
    pub const MSDF: u32 = 3;
    /// Pixel art (sprite sheets, tilesets): RGBA8, sRGB, lossless, no
    /// mips, sampled nearest by the runtime.
    pub const PIXEL: u32 = 4;
    /// Single-channel linear data (AO, height, masks): UASTC, linear,
    /// transcoded to 4 bpp BC4 / EAC R11 where supported.
    pub const SINGLE: u32 = 5;
}

/// [`TextureMeta::codec`] values.
pub mod codec {
    pub const ETC1S: u32 = 0;
    pub const UASTC: u32 = 1;
    pub const RGBA8: u32 = 2;
}

row!(
    /// The root of a texture blob; the `ktx2` section is the KTX2 file.
    TextureMeta, "og.Texture" {
        width: u32,
        height: u32,
        levels: u32,
        kind: u32,
        codec: u32,
        /// 0 sRGB, 1 linear.
        color_space: u32,
        has_alpha: u32,
        /// The KTX2 supercompression scheme (1 BasisLZ, 2 Zstandard, 3 zlib).
        supercompression: u32,
        /// Pre-baked linear mean RGB of the source image for real-time GI.
        mean_r: f32,
        mean_g: f32,
        mean_b: f32,
        /// Cook-time 128-bit content hash (eliminates runtime SipHash over KTX2).
        content_hash_0: u32,
        content_hash_1: u32,
        content_hash_2: u32,
        content_hash_3: u32,
    }
);

impl TextureMeta {
    #[inline]
    pub const fn content_hash_u64(&self) -> u64 {
        manifest::join_u64(self.content_hash_0, self.content_hash_1)
            ^ manifest::join_u64(self.content_hash_2, self.content_hash_3)
    }

    #[inline]
    pub const fn has_content_hash(&self) -> bool {
        (self.content_hash_0 | self.content_hash_1 | self.content_hash_2 | self.content_hash_3) != 0
    }
}

row!(
    /// The root of a texture array blob (a `file['texture-array']` declaration):
    /// `layers` same-sized layers, each an `og.Texture` blob of its own
    /// (`<id>#layer<n>`, named in `layers` [`ArrayLayerRow`]), which the
    /// runtime uploads as one 2D-array texture.
    TextureArrayMeta, "og.TextureArray" {
        width: u32,
        height: u32,
        layers: u32,
        /// Mip levels each layer is cooked with.
        levels: u32,
        /// [`kind`]: colour, normal, linear or pixel.
        kind: u32,
    }
);

row!(
    /// A texture array's layer: its texture's asset id in `strings`.
    ArrayLayerRow, "og.TextureArrayLayer" {
        name_offset: u32,
        name_len: u32,
    }
);

/// The texture array blob.
pub struct TextureArray;
impl BlobKind for TextureArray {
    const NAME: &'static str = "og.TextureArray";
    fn schemas() -> Vec<Schema> {
        vec![TextureArrayMeta::schema(), ArrayLayerRow::schema()]
    }
}

row!(
    /// The root of a video blob (a `file.video` declaration, cooked by
    /// ffmpeg). A clip (`streamed` 0): its frames are the layers of the
    /// texture array `<id>#frames`. A stream (`streamed` 1): its frames are
    /// the AV1 units of `<id>#stream` ([`VideoStreamMeta`]), decoded as it
    /// plays, and its first frame the texture `<id>#poster`. Its sound
    /// (when `audio` is 1) is the sound `<id>#audio` either way.
    VideoMeta, "og.Video" {
        width: u32,
        height: u32,
        frames: u32,
        fps: u32,
        /// frames / fps.
        seconds: f32,
        /// 1 when `<id>#audio` was cooked.
        audio: u32,
        /// [`kind`]: colour or pixel.
        kind: u32,
        /// 1: streamed (`<id>#stream`, `<id>#poster`); 0: a clip (`<id>#frames`).
        streamed: u32,
        /// A stream's [`video_codec`]; 0 for a clip.
        codec: u32,
        /// 1 when the footage was made by a generative model (`aiGenerated true`).
        ai_generated: u32,
        /// 1: its frames carry the source's alpha (`alpha true`). A clip's
        /// layers hold it; a stream's units are each a picture twice its
        /// height, the colour above and the alpha as luma below (packed
        /// alpha), which the decoder folds into the frame's alpha.
        alpha: u32,
    }
);

/// The codecs a stream is cooked in.
pub mod video_codec {
    /// AV1, 8-bit 4:2:0, in temporal units of the low-overhead OBU format.
    pub const AV1: u32 = 1;
    /// H.264, 8-bit 4:2:0, no B-frames: each unit an MP4 sample (NAL units
    /// behind their lengths), `config` the `avcC` record.
    pub const H264: u32 = 2;
    /// HEVC, 8-bit 4:2:0, no B-frames: each unit an MP4 sample, `config`
    /// the `hvcC` record.
    pub const HEVC: u32 = 3;
}

/// The video blob.
pub struct Video;
impl BlobKind for Video {
    const NAME: &'static str = "og.Video";
    fn schemas() -> Vec<Schema> {
        vec![VideoMeta::schema()]
    }
}

row!(
    /// The root of a video stream blob (`<id>#stream` of a streamed
    /// video, or one of its renditions): its index. The `config`
    /// section is the codec's configuration (AV1: the sequence header OBU;
    /// H.264 and HEVC: the `avcC` or `hvcC` record), `units` one
    /// [`VideoUnitRow`] per frame (frame n is unit n, shown at n / fps). The
    /// units' bytes are in its chunks (`<stream id>.<n>`, [`VideoChunkMeta`]),
    /// each `chunk_frames` frames from a key frame on, so a player fetches
    /// only the part it plays.
    VideoStreamMeta, "og.VideoStream" {
        /// [`video_codec`].
        codec: u32,
        width: u32,
        height: u32,
        frames: u32,
        fps: u32,
        /// Frames from one key frame to the next (the longest a seek decodes).
        key_interval: u32,
        /// Frames in each chunk but the last (a multiple of the key frame
        /// interval: chunk n starts on the key frame `n · chunk_frames`).
        chunk_frames: u32,
        /// Its chunks: `ceil(frames / chunk_frames)`.
        chunks: u32,
    }
);

row!(
    /// One frame's unit: where it is in its chunk's `data`.
    VideoUnitRow, "og.VideoUnit" {
        /// From the start of its chunk's `data`.
        offset: u32,
        size: u32,
        /// 1: a key frame, where decoding may start.
        key: u32,
    }
);

/// The video stream blob.
pub struct VideoStream;
impl BlobKind for VideoStream {
    const NAME: &'static str = "og.VideoStream";
    fn schemas() -> Vec<Schema> {
        vec![VideoStreamMeta::schema(), VideoUnitRow::schema()]
    }
}

row!(
    /// The root of a video chunk blob (`<stream id>.<n>`): its `data`
    /// section is the units of frames `first .. first + frames`, as the
    /// stream's [`VideoUnitRow`]s place them.
    VideoChunkMeta, "og.VideoChunk" {
        /// Its index in the stream.
        chunk: u32,
        /// Its first frame (a key frame) and how many it holds.
        first: u32,
        frames: u32,
    }
);

/// A chunk of a video stream.
pub struct VideoChunk;
impl BlobKind for VideoChunk {
    const NAME: &'static str = "og.VideoChunk";
    fn schemas() -> Vec<Schema> {
        vec![VideoChunkMeta::schema()]
    }
}

/// The texture blob.
pub struct Texture;
impl BlobKind for Texture {
    const NAME: &'static str = "og.Texture";
    fn schemas() -> Vec<Schema> {
        vec![TextureMeta::schema()]
    }
}

// ── sound ────────────────────────────────────────────────────────────────

/// `SoundMeta::codec` values.
pub mod sound_codec {
    /// QOA: the `qoa` section.
    pub const QOA: u32 = 0;
    /// Opus (`crate::opus`): the `opus` section, whole or chunked.
    pub const OPUS: u32 = 1;
}

row!(
    /// The root of a sound blob. With `codec` QOA the `qoa` section is a QOA
    /// file; with `codec` Opus the `opus` section is an Opus sound
    /// (`crate::opus`: self-contained blocks of 0.48 s at 48 kHz). When cooked
    /// in chunks (`chunk_count` > 0), this blob holds the header (with the
    /// whole length) and the first `chunk_frames` blocks (QOA frames or Opus
    /// blocks), and chunk `n` (1..chunk_count) is the blob `<id>#chunk<n>`
    /// ([`SoundChunkMeta`]).
    SoundMeta, "og.Sound" {
        sample_rate: u32,
        channels: u32,
        /// Samples per channel.
        frames: u32,
        /// Blocks per chunk (QOA frames of 5120 samples, or Opus blocks of 23,040 samples); 0: not chunked.
        chunk_frames: u32,
        /// Chunks, the first included; 0: not chunked.
        chunk_count: u32,
        /// [`sound_codec`]: QOA (0) or Opus (1).
        codec: u32,
    }
);

/// The sound blob.
pub struct Sound;
impl BlobKind for Sound {
    const NAME: &'static str = "og.Sound";
    fn schemas() -> Vec<Schema> {
        vec![SoundMeta::schema()]
    }
}

row!(
    /// The root of a chunk of a sound cooked in chunks (`<id>#chunk<n>`);
    /// its `qoa` section holds QOA frames without a file header, or its `opus`
    /// section holds Opus blocks indexed by `og_bundle::opus::encode_chunk`.
    SoundChunkMeta, "og.SoundChunk" {
        /// The chunk's index (1 and up: the first is in the sound's blob).
        chunk: u32,
        /// Its first block (QOA frame or Opus block) in the whole file, and how many it holds.
        first_frame: u32,
        frame_count: u32,
    }
);

/// A chunk of a sound cooked in chunks.
pub struct SoundChunk;
impl BlobKind for SoundChunk {
    const NAME: &'static str = "og.SoundChunk";
    fn schemas() -> Vec<Schema> {
        vec![SoundChunkMeta::schema()]
    }
}

// ── font ─────────────────────────────────────────────────────────────────

/// The named code point sets a font declaration takes (`charset`),
/// in the order [`charset_words`] names them.
pub const CHARSET_WORDS: [&str; 8] = [
    "latin",
    "ascii",
    "punct",
    "cjk-punct",
    "kana",
    "hangul",
    "arabic",
    "all",
];

/// The code points a charset word names.
// A charset is a list of ranges and some charsets are one range: clippy's
// single_range_in_vec_init reads `vec![a..=b]` as a mistaken `(a..=b).collect()`.
#[allow(clippy::single_range_in_vec_init)]
pub fn charset(word: &str) -> Option<Vec<std::ops::RangeInclusive<u32>>> {
    Some(match word {
        "ascii" => vec![0x20..=0x7e],
        "latin" => vec![0x20..=0x7e, 0xa0..=0xff],
        "punct" => vec![0x2000..=0x206f],
        "cjk-punct" => vec![0x3000..=0x303f, 0xff00..=0xffef],
        "kana" => vec![0x3040..=0x30ff],
        "hangul" => vec![0x1100..=0x11ff, 0x3130..=0x318f, 0xac00..=0xd7af],
        "arabic" => vec![
            0x0600..=0x06ff,
            0x0750..=0x077f,
            0xfb50..=0xfdff,
            0xfe70..=0xfeff,
        ],
        "all" => vec![0..=0x10ffff],
        _ => return None,
    })
}

/// The charset words a cooked font's glyphs show (its font declaration's
/// `font { charset … }` as far as the atlas tells: a word whose ranges hold
/// at least 8 of its glyphs not already named; `latin` over `ascii` when
/// Latin-1 is there), and how many glyphs no word names (its `chars`). The
/// cooked blob keeps the glyphs, not the words: what a missing-glyph
/// warning says of the font.
pub fn charset_words(codepoints: &[u32]) -> (Vec<&'static str>, usize) {
    let within =
        |word: &str, c: u32| charset(word).is_some_and(|r| r.iter().any(|r| r.contains(&c)));
    let mut named: Vec<&'static str> = Vec::new();
    let mut left: Vec<u32> = codepoints.to_vec();
    for word in CHARSET_WORDS {
        if word == "all" || (word == "ascii" && named.contains(&"latin")) {
            continue;
        }
        let hits = left.iter().filter(|&&c| within(word, c)).count();
        let enough = if word == "latin" {
            // Latin-1's upper half, beyond ASCII.
            left.iter().filter(|&&c| (0xa0..=0xff).contains(&c)).count() >= 8
        } else {
            hits >= 8
        };
        if enough {
            named.push(word);
            left.retain(|&c| !within(word, c));
        }
    }
    (named, left.len())
}

row!(
    /// The root of a font blob: metrics in em units, the atlas pages' size.
    /// Glyphs by id are keyed past Unicode ([`GLYPH_ID_KEYS`]).
    FontMeta, "og.Font" {
        units_per_em: u32,
        /// Atlas pixels per em.
        em_px: f32,
        /// The distance range in atlas pixels (the field spans +-range/2).
        px_range: f32,
        ascender: f32,
        descender: f32,
        line_gap: f32,
        glyph_count: u32,
        page_count: u32,
        page_width: u32,
        /// Every page's height but the last's, which is cut to the rows it
        /// uses (its KTX2 holds its own size).
        page_height: u32,
        /// Code points of the source font that were not cooked (outside the charset).
        uncooked_codepoints: u32,
    }
);

row!(
    /// One glyph, sorted by key. Plane bounds are in em relative to the
    /// pen position (y up); atlas bounds in pixels of page `page`, rows top
    /// to bottom. A glyph with no outline (space) has empty bounds.
    GlyphRow, "og.FontGlyph" {
        /// A character's code point, or a glyph by id (a shaped form) at
        /// [`GLYPH_ID_KEYS`] + its id ([`GlyphRow::key`]).
        codepoint: u32,
        page: u32,
        advance: f32,
        plane_left: f32, plane_bottom: f32, plane_right: f32, plane_top: f32,
        atlas_x: u32, atlas_y: u32, atlas_w: u32, atlas_h: u32,
    }
);

/// Where a font blob keys its glyphs by id (shaped forms: ligatures,
/// joined letters, features' alternates): [`GlyphRow::codepoint`] is this
/// plus the glyph id, past every Unicode code point, so no character a
/// font maps (an icon font's private-use ones included) can name one.
pub const GLYPH_ID_KEYS: u32 = 0x11_0000;

impl GlyphRow {
    /// The glyph's key: its character, or its glyph id (`None`: neither,
    /// a row no cook writes).
    pub fn key(&self) -> Option<og_draw::GlyphKey> {
        match self.codepoint.checked_sub(GLYPH_ID_KEYS) {
            Some(id) => u16::try_from(id).ok().map(og_draw::GlyphKey::Id),
            None => char::from_u32(self.codepoint).map(og_draw::GlyphKey::Char),
        }
    }

    /// The row key of glyph `key` ([`GlyphRow::codepoint`]).
    pub fn code(key: og_draw::GlyphKey) -> u32 {
        match key {
            og_draw::GlyphKey::Char(c) => c as u32,
            og_draw::GlyphKey::Id(id) => GLYPH_ID_KEYS + u32::from(id),
        }
    }
}

row!(
    /// One kerning pair: `adjust` em added to the advance of `left` when
    /// `right` follows it (negative pulls them together).
    KernRow, "og.FontKern" {
        left: u32,
        right: u32,
        adjust: f32,
    }
);

/// The font blob.
pub struct Font;
impl BlobKind for Font {
    const NAME: &'static str = "og.Font";
    fn schemas() -> Vec<Schema> {
        vec![FontMeta::schema(), GlyphRow::schema(), KernRow::schema()]
    }
}
