use super::*;

row!(
    /// Native animation graph with local clip slots and model bindings.
    AnimGraphMeta, "og.AnimGraph" { data_bytes: u32 }
);
pub struct AnimGraph;
impl BlobKind for AnimGraph {
    const NAME: &'static str = "og.AnimGraph";
    fn schemas() -> Vec<Schema> {
        vec![AnimGraphMeta::schema()]
    }
}

row!(
    /// An authored scalar/vector lattice, values in the `values` section.
    FieldMeta, "og.Field" {
        width: u32,
        height: u32,
        depth: u32,
        channels: u32,
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
        spacing_x: f32,
        spacing_y: f32,
        spacing_z: f32,
    }
);

pub struct Field;
impl BlobKind for Field {
    const NAME: &'static str = "og.Field";
    fn schemas() -> Vec<Schema> {
        vec![FieldMeta::schema()]
    }
}

// ── tilemaps ─────────────────────────────────────────────────────────────

row!(
    /// Native tileset from a checked TS declaration or an external map import.
    TilesetMeta, "og.Tileset" {
        /// Bytes of the native tileset in `data`.
        data_bytes: u32,
    }
);

/// The tileset blob: `data` holds checked native fields, not author text.
pub struct Tileset;
impl BlobKind for Tileset {
    const NAME: &'static str = "og.Tileset";
    fn schemas() -> Vec<Schema> {
        vec![TilesetMeta::schema()]
    }
}

row!(
    /// The root of a tilemap blob (checked TypeScript, a Tiled `.tmj` or
    /// an LDtk `.ldtk`).
    TilemapMeta, "og.Tilemap" {
        width: u32,
        height: u32,
        tile_width_px: u32,
        tile_height_px: u32,
        /// World units per tile width.
        unit: f32,
        layer_count: u32,
        object_count: u32,
        tileset_count: u32,
        prop_count: u32,
    }
);

/// [`MapLayerRow::flags`] bits.
pub mod layer_flag {
    pub const VISIBLE: u32 = 1;
    pub const COLLISION: u32 = 2;
    pub const REPEAT_X: u32 = 4;
    pub const REPEAT_Y: u32 = 8;
    /// A terrain layer: `terrain_*` names its terrain.
    pub const TERRAIN: u32 = 16;
    /// Kept out of 2D lighting (`og_tilemap::Layer::lit` false). A clear
    /// bit is lit, so blobs cooked before it light their layers.
    pub const UNLIT: u32 = 32;
    /// One collider per solid cell off the orthogonal grid
    /// (`og_tilemap::Layer::cell_colliders`). A clear bit merges
    /// them, so blobs cooked before it keep their bytes.
    pub const CELL_COLLIDERS: u32 = 64;
}

row!(
    /// One layer: its `width × height` cells start at `cell_offset` (in
    /// cells) of the `cells` section (u32 little-endian per cell, the
    /// `og_tilemap::Layer::cells` encoding).
    MapLayerRow, "og.TilemapLayer" {
        name_offset: u32,
        name_len: u32,
        tileset: u32,
        terrain_offset: u32,
        terrain_len: u32,
        parallax_x: f32,
        parallax_y: f32,
        offset_x: f32,
        offset_y: f32,
        opacity: f32,
        flags: u32,
        z: i32,
        cell_offset: u32,
        /// `og_tilemap::Layer::collider_layers` (0: the og.Tilemap's).
        collider_layers: u32,
        /// `og_tilemap::Layer::collider_mask` (0: every layer).
        collider_mask: u32,
    }
);

row!(
    /// A map object in map-local world units (top-left corner, y up), with
    /// `prop_count` rows of `props` from `prop_first`.
    MapObjectRow, "og.TilemapObject" {
        name_offset: u32,
        name_len: u32,
        kind_offset: u32,
        kind_len: u32,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        prop_first: u32,
        prop_count: u32,
    }
);

row!(
    /// A key and value of an object's properties.
    MapPropRow, "og.TilemapProp" {
        key_offset: u32,
        key_len: u32,
        value_offset: u32,
        value_len: u32,
    }
);

row!(
    /// A map's tileset: `embedded` 0 indexes its ID in `strings`;
    /// 1 indexes native tileset bytes in `embedded`.
    MapTilesetRow, "og.TilemapTileset" {
        embedded: u32,
        offset: u32,
        len: u32,
    }
);

/// The tilemap blob: external tileset IDs live in `strings`; embedded native
/// tilesets live in `embedded`, addressed by `MapTilesetRow` byte ranges.
pub struct Tilemap;
impl BlobKind for Tilemap {
    const NAME: &'static str = "og.Tilemap";
    fn schemas() -> Vec<Schema> {
        vec![
            TilemapMeta::schema(),
            MapLayerRow::schema(),
            MapObjectRow::schema(),
            MapPropRow::schema(),
            MapTilesetRow::schema(),
        ]
    }
}

// ── flipbooks ────────────────────────────────────────────────────────────

row!(
    /// The root of a native flipbook sheet blob.
    FlipbookMeta, "og.Flipbook" {
        /// Bytes of the little-endian sheet fields in `sheet`.
        data_bytes: u32,
    }
);

/// The flipbook sheet blob: `sheet` holds validated native fields.
pub struct Flipbook;
impl BlobKind for Flipbook {
    const NAME: &'static str = "og.Flipbook";
    fn schemas() -> Vec<Schema> {
        vec![FlipbookMeta::schema()]
    }
}

// ── 2D rigs ──────────────────────────────────────────────────────────────

row!(
    /// The root of a native 2D rig blob.
    Rig2DMeta, "og.Rig2D" {
        /// Bytes of the validated native rig in `data`.
        data_bytes: u32,
    }
);

/// The 2D rig blob: `data` holds the native rig fields, including resolved
/// indices and animation channels. No author text is kept or parsed at load.
pub struct Rig2D;
impl BlobKind for Rig2D {
    const NAME: &'static str = "og.Rig2D";
    fn schemas() -> Vec<Schema> {
        vec![Rig2DMeta::schema()]
    }
}

// ── E6: behaviours and navmeshes ─────────────────────────────────────────

row!(
    /// The root of a compiled behaviour blob.
    BehaviourMeta, "og.Behaviour" {
        /// Bytes of the native fields in `data`.
        data_bytes: u32,
    }
);

/// Native behaviour fields, including resolved subtree nodes, decoded by og-ai.
pub struct Behaviour;
impl BlobKind for Behaviour {
    const NAME: &'static str = "og.Behaviour";
    fn schemas() -> Vec<Schema> {
        vec![BehaviourMeta::schema()]
    }
}

row!(
    /// The root of a native dialogue blob.
    DialogueMeta, "og.Dialogue" {
        /// Bytes of the validated native asset in `data`.
        data_bytes: u32,
    }
);

/// The dialogue blob: `data` holds native og-story fields, never author text.
pub struct Dialogue;
impl BlobKind for Dialogue {
    const NAME: &'static str = "og.Dialogue";
    fn schemas() -> Vec<Schema> {
        vec![DialogueMeta::schema()]
    }
}

row!(
    /// The root of a native quest blob.
    QuestMeta, "og.Quest" {
        /// Bytes of the validated native asset in `data`.
        data_bytes: u32,
    }
);

/// The quest blob: `data` holds native og-story fields, never author text.
pub struct Quest;
impl BlobKind for Quest {
    const NAME: &'static str = "og.Quest";
    fn schemas() -> Vec<Schema> {
        vec![QuestMeta::schema()]
    }
}

row!(
    /// Native reflected rows and identity/localization metadata.
    TableMeta, "og.Table" {
        row_count: u32,
    }
);

/// `rows` holds packed reflected values; `schema` and `info` describe them.
pub struct Table;
impl BlobKind for Table {
    const NAME: &'static str = "og.Table";
    fn schemas() -> Vec<Schema> {
        vec![TableMeta::schema()]
    }
}

row!(
    /// A humanoid map; string ranges address the UTF-8 `strings` section.
    RigMeta, "og.Rig" {
        scheme_offset: u32, scheme_len: u32,
        /// Whether the two explicit ankle heights are present.
        foot_height: u32,
        left_height: f32, right_height: f32,
    }
);

row!(
    /// One standard bone override; a zero `mapped` explicitly unmaps it.
    RigBoneRow, "og.RigBone" {
        bone: u32, mapped: u32,
        node_offset: u32, node_len: u32,
    }
);

/// Native humanoid naming scheme, optional ankle heights and bone overrides.
pub struct Rig;
impl BlobKind for Rig {
    const NAME: &'static str = "og.Rig";
    fn schemas() -> Vec<Schema> {
        vec![RigMeta::schema(), RigBoneRow::schema()]
    }
}

row!(
    /// A checked reaction; string ranges address the UTF-8 `strings` section.
    MotionActionMeta, "og.MotionAction" {
        source_offset: u32, source_len: u32,
        clip_offset: u32, clip_len: u32,
        rig_offset: u32, rig_len: u32,
        hold_start: f32, hold_end: f32,
        /// 0 no contact, 1 left, 2 right.
        hand: u32,
        target_x: f32, target_y: f32, target_z: f32,
    }
);

pub struct MotionAction;
impl BlobKind for MotionAction {
    const NAME: &'static str = "og.MotionAction";
    fn schemas() -> Vec<Schema> {
        vec![MotionActionMeta::schema()]
    }
}

row!(
    /// An og-motion-train file (a `.safetensors` of the shared contract) or
    /// an MJCF body (`.xml`), ONNX policy or reference motion (`.npz`), checked by the cook and kept whole in `file`.
    MotionFileMeta, "og.MotionFile" {
        /// 0 `og-rig/1`, 1 `og-motion-clip/1`, 2 `og-lmm/1`, 3 `og-embodied/2`, 4 `og-motor-skill/1`, 5 `soma-handoff/1`, 6 an MJCF body (`.xml`), 7 an ONNX policy (`.onnx`), 8 a reference motion (`.npz`).
        format: u32,
        /// Bytes of the file in `file`.
        bytes: u32,
    }
);

pub struct MotionFile;
impl BlobKind for MotionFile {
    const NAME: &'static str = "og.MotionFile";
    fn schemas() -> Vec<Schema> {
        vec![MotionFileMeta::schema()]
    }
}

row!(
    /// The root of a checked, resolved native look blob.
    LookMeta, "og.Look" {
        /// Bytes of native look values in `data`.
        data_bytes: u32,
    }
);

/// The look blob: `data` holds resolved native resource patches. Loading
/// decodes values, never an author language; asset loading is the caller's.
pub struct Look;
impl BlobKind for Look {
    const NAME: &'static str = "og.Look";
    fn schemas() -> Vec<Schema> {
        vec![LookMeta::schema()]
    }
}

row!(
    /// The root of a palette blob (a `.hex` or `.gpl` file).
    PaletteMeta, "og.Palette" {
        /// Colours in `rgb`.
        count: u32,
    }
);

/// The palette blob: `rgb` holds `count` sRGB colours, three bytes each.
pub struct Palette;
impl BlobKind for Palette {
    const NAME: &'static str = "og.Palette";
    fn schemas() -> Vec<Schema> {
        vec![PaletteMeta::schema()]
    }
}

row!(
    /// The root of a navmesh blob (a checked `file.navmesh` declaration): the
    /// Recast voxel grid, tile dimensions, border size and the agent it was baked for.
    NavMeshMeta, "og.NavMesh" {
        cell_size: f32,
        cell_height: f32,
        agent_height: f32,
        agent_radius: f32,
        agent_climb: f32,
        max_slope: f32,
        tile_size: u32,
        max_error: f32,
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
        width: u32,
        depth: u32,
        tiles_x: u32,
        tiles_z: u32,
        border_size: u32,
    }
);

row!(
    /// One Detour-grade navmesh tile: world bounds and ranges into `verts`,
    /// `polys`, `detail_verts`, `detail_tris`, `bv_nodes` and `tile_layers_lz4`.
    NavTileRow, "og.NavMesh.tile" {
        bmin_x: f32,
        bmin_y: f32,
        bmin_z: f32,
        bmax_x: f32,
        bmax_y: f32,
        bmax_z: f32,
        vert_first: u32,
        vert_count: u32,
        poly_first: u32,
        poly_count: u32,
        detail_vert_first: u32,
        detail_vert_count: u32,
        detail_tri_first: u32,
        detail_tri_count: u32,
        bv_first: u32,
        bv_count: u32,
        layer_offset: u32,
        layer_len: u32,
    }
);

row!(
    /// One tile vertex in world space.
    NavVertRow, "og.NavMesh.vert" {
        x: f32,
        y: f32,
        z: f32,
    }
);

row!(
    /// One convex polygon (up to 6 vertices, packed 44-byte row): packed
    /// vertex indices, packed intra-tile neighbors, vertex count / area / region,
    /// and detail sub-mesh ranges.
    NavPolyRow, "og.NavMesh.poly" {
        verts_01: u32,
        verts_23: u32,
        verts_45: u32,
        neis_01: u32,
        neis_23: u32,
        neis_45: u32,
        meta_packed: u32,
        detail_vert_base: u32,
        detail_counts: u32,
        detail_tri_base: u32,
        flags_pad: u32,
    }
);

row!(
    /// One 16-bit quantized AABB node of a tile's spatial BVTree (16 bytes).
    NavBvNodeRow, "og.NavMesh.bv" {
        bmin_xy: u32,
        bmin_z_bmax_x: u32,
        bmax_yz: u32,
        index: i32,
    }
);

/// The navmesh blob: `meta`, `tiles`, `verts`, `polys`, `bv_nodes`, plus raw
/// sections `detail_verts` (f32 triples), `detail_tris` (u8 triples) and
/// `tile_layers_lz4` (LZ4-compressed per-tile eroded Recast compact heightfields
/// for independent single-tile dynamic rebuilds). Cross-tile `ExtLink` portals
/// are connected at load.
pub struct NavMesh;
impl BlobKind for NavMesh {
    const NAME: &'static str = "og.NavMesh";
    fn schemas() -> Vec<Schema> {
        vec![
            NavMeshMeta::schema(),
            NavTileRow::schema(),
            NavVertRow::schema(),
            NavPolyRow::schema(),
            NavBvNodeRow::schema(),
        ]
    }
}

// ── E6: string tables ────────────────────────────────────────────────────

row!(
    /// Native locale metadata; ranges address UTF-8 `text` bytes.
    StringsMeta, "og.Strings" {
        locale_offset: u32, locale_len: u32,
        fallback_offset: u32, fallback_len: u32,
        base: u32,
        /// 0 left to right, 1 right to left.
        direction: u32,
    }
);

row!(
    /// One ICU message; both key and source ranges address `text`.
    StringEntryRow, "og.StringEntry" {
        key_offset: u32, key_len: u32,
        message_offset: u32, message_len: u32,
    }
);
row!(
    /// An ordered font asset ID in `text`.
    StringFontRow, "og.StringFont" { offset: u32, len: u32 }
);

/// Locale metadata, ordered fonts and ICU message sources, without author text.
pub struct Strings;
impl BlobKind for Strings {
    const NAME: &'static str = "og.Strings";
    fn schemas() -> Vec<Schema> {
        vec![
            StringsMeta::schema(),
            StringEntryRow::schema(),
            StringFontRow::schema(),
        ]
    }
}

row!(
    /// Native font-pack metadata; the name is a UTF-8 range in `strings`.
    FontPackMeta, "og.FontPack" {
        name_offset: u32,
        name_len: u32,
    }
);

row!(
    /// A UTF-8 range in `strings`, in the ordered `faces` or `languages` table.
    FontPackStringRow, "og.FontPackString" { offset: u32, len: u32 }
);
row!(
    /// One sorted, disjoint inclusive Unicode coverage range.
    FontPackRangeRow, "og.FontPackRange" { start: u32, end: u32 }
);

/// The font pack's native languages, ordered face IDs and cmap coverage.
pub struct FontPack;
impl BlobKind for FontPack {
    const NAME: &'static str = "og.FontPack";
    fn schemas() -> Vec<Schema> {
        vec![
            FontPackMeta::schema(),
            FontPackStringRow::schema(),
            FontPackRangeRow::schema(),
        ]
    }
}

row!(
    /// An ICU word dictionary a font pack ships (`<pack>#<dictionary>`);
    /// its `data` section holds og-i18n's `segmenter` bytes.
    WordDictionaryMeta, "og.WordDictionary" { data_bytes: u32 }
);

/// One of a font pack's ICU word dictionaries, its own output so that it
/// is fetched after the boot.
pub struct WordDictionary;
impl BlobKind for WordDictionary {
    const NAME: &'static str = "og.WordDictionary";
    fn schemas() -> Vec<Schema> {
        vec![WordDictionaryMeta::schema()]
    }
}

// ── depth S2: timelines ──────────────────────────────────────────────────

row!(
    /// The root of a timeline blob (`og.TimelineAsset`).
    TimelineMeta, "og.TimelineAsset" {
        /// Bytes of the native binary timeline payload in `data`.
        data_bytes: u32,
        /// Its tracks.
        tracks: u32,
        /// Its duration in seconds.
        duration: f32,
    }
);

/// The timeline blob: `data` holds the native binary timeline
/// (`og_timeline::Timeline::to_bytes`, its caption files imported as keys),
/// decoded directly by `og_timeline::Timeline::from_bytes`.
pub struct Timeline;
impl BlobKind for Timeline {
    const NAME: &'static str = "og.TimelineAsset";
    fn schemas() -> Vec<Schema> {
        vec![TimelineMeta::schema()]
    }
}

// ── destruction: prefractured models ─────────────────────────────────────

row!(
    /// The root of a fracture blob (`<model>#fracture`, a model with a
    /// `fracture` block).
    FractureMeta, "og.Fracture" {
        /// Its chunks, support chunks and their children together.
        chunks: u32,
        /// Its support chunks.
        support: u32,
        /// The bonds of its support graph.
        bonds: u32,
        /// Bytes of the asset in `asset` (`og_physics_data::fracture::FractureAsset::to_bytes`).
        asset_bytes: u32,
    }
);

/// The fracture blob: `asset` holds the chunks, the hierarchy, the bonds
/// and the anchors (`og_physics_data::fracture::FractureAsset`), which og-runtime decodes.
pub struct Fracture;
impl BlobKind for Fracture {
    const NAME: &'static str = "og.Fracture";
    fn schemas() -> Vec<Schema> {
        vec![FractureMeta::schema()]
    }
}

// ── HLOD: a scene's distant proxies ──────────────────────────────────────

row!(
    /// The root of an HLOD blob (`<scene>#hlod`, a scene with an `hlod`
    /// block).
    HlodMeta, "og.Hlod" {
        node_count: u32,
        member_count: u32,
        /// The leaves' cell size and error in metres, as the scene asks.
        size: f32,
        error: f32,
    }
);

row!(
    /// One node of a scene's HLOD tree, in depth-first order (a node, then
    /// its children's subtrees): the proxy model `<scene>#hlod-<index>`
    /// (`crate::hlod::node_id`) stands in for its members.
    HlodNodeRow, "og.HlodNode" {
        /// Its parent's index ([`NONE`]: a root).
        parent: u32,
        /// The index after its last descendant: its children are the
        /// nodes from the one after it whose parent it is.
        end: u32,
        /// Its members, its descendants' together: a range of `members`.
        member_first: u32,
        member_count: u32,
        /// 0 for a leaf's cell size, each level above twice as wide.
        level: u32,
        /// The sphere around its members, in the scene's space.
        center_x: f32, center_y: f32, center_z: f32,
        radius: f32,
        /// How far its proxy stands off its members (their surface and
        /// what a texel of it holds), in metres: the proxy is drawn while
        /// this projects under a pixel (og-render's `lod`).
        error: f32,
    }
);

row!(
    /// One member of an HLOD tree: a model entity of the scene and where
    /// the cook read it standing, as the first three rows of its matrix in
    /// the scene's space (`x' = xx x + xy y + xz z + xt`).
    HlodMemberRow, "og.HlodMember" {
        /// Its index in the scene's `entities`.
        entity: u32,
        xx: f32, xy: f32, xz: f32, xt: f32,
        yx: f32, yy: f32, yz: f32, yt: f32,
        zx: f32, zy: f32, zz: f32, zt: f32,
    }
);

row!(
    /// A cell under a node over cells: the node, the cell entity of the
    /// scene (its index in the scene's `entities`) and the root of the
    /// cell's sub-scene's tree the node stands in for, drawn at the cell;
    /// with the cell's matrix in the scene's space as the cook read it.
    HlodCellRow, "og.HlodCell" {
        node: u32,
        entity: u32,
        root: u32,
        xx: f32, xy: f32, xz: f32, xt: f32,
        yx: f32, yy: f32, yz: f32, yt: f32,
        zx: f32, zy: f32, zz: f32, zt: f32,
    }
);

/// The HLOD blob: `nodes` [`HlodNodeRow`], `members` [`HlodMemberRow`] and
/// `cells` [`HlodCellRow`].
pub struct Hlod;
impl BlobKind for Hlod {
    const NAME: &'static str = "og.Hlod";
    fn schemas() -> Vec<Schema> {
        vec![
            HlodMeta::schema(),
            HlodNodeRow::schema(),
            HlodMemberRow::schema(),
            HlodCellRow::schema(),
        ]
    }
}

// ── depth S7: baked lighting ─────────────────────────────────────────────

row!(
    /// Native scene lighting bindings and their captured KTX2 pages.
    LightmapMeta, "og.LightmapAsset" {
        scene_offset: u32,
        scene_len: u32,
        scene_hash: u64,
        source_offset: u32,
        source_len: u32,
        samples: u32,
        seconds: f32,
        /// Bytes of the pages' KTX2 file in `pages`.
        pages_bytes: u32,
        /// Lightmap pages (array layers).
        pages: u32,
        width: u32,
        height: u32,
    }
);

row!(
    /// Model binding, with a range in the ordered parts table.
    LightmapModelRow, "og.LightmapModel" {
        entity_offset: u32, entity_len: u32,
        asset_offset: u32, asset_len: u32,
        hash: u64,
        parts_start: u32, parts_count: u32,
    }
);
row!(
    /// Vertex remapping into the xref/UV and index tables.
    LightmapPartRow, "og.LightmapPart" {
        vertices: u32,
        xref_start: u32, xref_count: u32,
        indices_start: u32, indices_count: u32,
    }
);
row!(
    /// A remapped source vertex and its UV/page coordinate.
    LightmapVertexRow, "og.LightmapVertex" {
        xref: u32, u: f32, v: f32, page: f32,
    }
);
row!(
    /// Irradiance lattice in world metres, x-fastest probes.
    LightmapVolumeRow, "og.LightmapVolume" {
        entity_offset: u32, entity_len: u32,
        min_x: f32, min_y: f32, min_z: f32,
        max_x: f32, max_y: f32, max_z: f32,
        count_x: u32, count_y: u32, count_z: u32,
        probes_start: u32, probes_count: u32,
    }
);

/// Native tables plus RGBA16F KTX2 pages. No embedded author document.
pub struct Lightmap;
impl BlobKind for Lightmap {
    const NAME: &'static str = "og.Lightmap";
    fn schemas() -> Vec<Schema> {
        vec![
            LightmapMeta::schema(),
            LightmapModelRow::schema(),
            LightmapPartRow::schema(),
            LightmapVertexRow::schema(),
            LightmapVolumeRow::schema(),
        ]
    }
}

// ── phase 2: terrain ─────────────────────────────────────────────────────

row!(
    /// The root of a terrain blob (a `file.terrain` declaration).
    TerrainMeta, "og.Terrain" {
        /// Extent along x and z in metres, centred on the terrain's origin.
        size_x: f32,
        size_z: f32,
        /// Height samples along x and z.
        columns: u32,
        rows: u32,
        /// og-render's TerrainLayout: quads per tile, control texels per
        /// tile (0: none) and pyramid levels.
        tile: u32,
        control: u32,
        levels: u32,
        /// The lowest and highest height (metres above the origin).
        height_min: f32,
        height_max: f32,
        /// The range every tile's 16-bit heights span: a 16-bit
        /// heightmap's declared `height` (so its samples keep their
        /// steps), else `height_min` to `height_max`.
        steps_min: f32,
        steps_max: f32,
        layers: u32,
        /// The control map's size (0: none).
        control_width: u32,
        control_height: u32,
        height_blend: f32,
        /// The clipmap's finest spacing (0: the samples') and quads per side (0: 64).
        lod_spacing: f32,
        lod_ring: u32,
        /// 1: casts shadows; 1: the game gets a collider.
        cast_shadows: u32,
        collision: u32,
        /// 1: the field was made by `generate`, not read from a heightmap.
        generated: u32,
        /// 1: a generated terrain's `sea`, at `sea_level` metres above the
        /// origin (og.terrain.load's TerrainInfo.seaLevel).
        sea: u32,
        sea_level: f32,
        /// A generated terrain's rivers, in metres along their samples.
        river_length: f32,
        /// Cells cut out as holes (0: none). With holes, each tile's
        /// heights stream ends with its hole mask (og-render-data's
        /// `HoleCounts::tile_mask`): a byte per sample's cell on its level.
        holes: u32,
        /// The control map's pages of four channels (one per four
        /// layers, then its tracks'; each tile's control texels hold them
        /// one after the other).
        control_pages: u32,
        /// 1: the last page is its roads' wheel tracks, and how they are
        /// drawn (og-render-data's `TrackLook`).
        tracks: u32,
        track_bright: f32,
        track_smooth: f32,
        track_depth: f32,
        track_loose: f32,
        track_ragged: f32,
        track_wet: f32,
        /// A generated terrain's rivers and lakes (its `rivers` and
        /// `lakes` sections).
        rivers: u32,
        lakes: u32,
    }
);

row!(
    /// One tile of the pyramid (in TerrainLayout's index order): its
    /// level and place, the range of its heights, its zlib'd 16-bit
    /// heights in `heights` and its zlib'd control texels in `control`.
    /// v3: a level past 0 holds its finer level's heights under a centred
    /// tent filter (og-render's `HeightPyramid`), no longer decimated.
    /// v4: the heights' stream goes on with the tile's horizon
    /// (`HeightPyramid::horizon`: `horizon_words()` little-endian u32s).
    /// v6: with holes, the stream ends with the tile's hole mask, one byte
    /// per sample's cell (0 kept, 255 cut), the mask the renderer and
    /// physics read as it is (v5 carried one bit per sample).
    TerrainTileRow, "og.Terrain.tile" {
        index: u32,
        level: u32,
        x: u32,
        z: u32,
        min: f32,
        max: f32,
        offset: u32,
        bytes: u32,
        control_offset: u32,
        control_bytes: u32,
    }
);

row!(
    /// One layer: its textures (ranges of `strings`; [`NONE`] for none)
    /// and og-render's `TerrainLayer` fields.
    TerrainLayerRow, "og.Terrain.layer" {
        albedo_at: u32,
        albedo_len: u32,
        normal_at: u32,
        normal_len: u32,
        r: f32,
        g: f32,
        b: f32,
        roughness: f32,
        tile: f32,
        triplanar: u32,
        normal_strength: f32,
        slope_min: f32,
        slope_max: f32,
        slope_fade: f32,
        altitude_min: f32,
        altitude_max: f32,
        altitude_fade: f32,
        /// og-render's `TerrainLayer` material v2 fields.
        anti_tiling: f32,
        height_contrast: f32,
        cover: f32,
        macro_tint: f32,
        /// og-render's `TerrainLayer::macro_color`.
        macro_r: f32,
        macro_g: f32,
        macro_b: f32,
        macro_relief: f32,
        /// Metres the drawn ground moves by the layer's height (og-render's
        /// `TerrainLayer::displacement`).
        displacement: f32,
        /// Each cell's own tone (og-render's `TerrainLayer::cell_variation`).
        cell_variation: f32,
        /// Metres from one bed to the next (og-render's `TerrainLayer::bedding`).
        bedding: f32,
        /// og-render's `TerrainLayer::surface_only` (0 or 1).
        surface_only: u32,
        /// og-render's `TerrainLayer::detail` and `detail_strength`.
        detail: f32,
        detail_strength: f32,
        /// og-render's `TerrainLayer::surface_tag`.
        surface_tag: u32,
        /// og-render's `TerrainLayer::soft` and `pressed`.
        soft_depth: f32,
        soft_firmness: f32,
        soft_rim: f32,
        soft_recovery: f32,
        soft_print: f32,
        soft_clods: f32,
        soft_slope: f32,
        soft_dust: f32,
        soft_powder: u32,
        pressed_dark: f32,
        pressed_gloss: f32,
    }
);

row!(
    /// The root of an instance set blob (a TS file.scatter's placed
    /// copies): how many instances its `set` section holds.
    InstanceSetMeta, "og.InstanceSet" {
        count: u32,
    }
);

/// The instance set blob: `meta` and `set`, the set as
/// og-render-data's `InstanceSet::encode` writes it (its origin, its count
/// and 32 bytes an instance).
pub struct InstanceSet;
impl BlobKind for InstanceSet {
    const NAME: &'static str = "og.InstanceSet";
    fn schemas() -> Vec<Schema> {
        vec![InstanceSetMeta::schema()]
    }
}

row!(
    /// One point of a generated river's centreline (the water stage's), in
    /// metres about the terrain's centre: the river it belongs to (rivers
    /// numbered from 0, each's points in order from its source down), the
    /// water's level, width as drawn, depth mid-stream, current mid-stream
    /// (m/s), how white it breaks (0 to 1) and the water it carries (m³/s).
    TerrainRiverRow, "og.Terrain.river" {
        river: u32,
        x: f32,
        z: f32,
        level: f32,
        width: f32,
        depth: f32,
        speed: f32,
        white: f32,
        flow: f32,
    }
);

row!(
    /// One generated lake: its level, surface (m²) and deepest point below
    /// the level, and its surface's triangles: `lake_vertices` rows from
    /// `vertex_start` and `lake_indices` u32s from `index_start`.
    TerrainLakeRow, "og.Terrain.lake" {
        level: f32,
        area: f32,
        depth: f32,
        vertex_start: u32,
        vertex_count: u32,
        index_start: u32,
        index_count: u32,
    }
);

row!(
    /// One vertex of a lake's surface, in metres about the terrain's centre.
    TerrainLakeVertexRow, "og.Terrain.lakeVertex" {
        x: f32,
        y: f32,
        z: f32,
    }
);

row!(
    /// One generated cliff face (og_worldgen::cliffs): the meshopt vertex
    /// stream of `vertex_count` rows (og.Terrain.cliffVertex) at
    /// `vertex_offset` of `cliff_vertices`, and the index stream of
    /// `index_count` u32s at `index_offset` of `cliff_indices`, drawn with terrain layer `layer` (u32::MAX: the
    /// layers' rules decide), its rock banded every `bed` metres, its faces
    /// `rise` metres high each (0: it is one, as high as it is). With
    /// `patch` above 0 it has aged, in patches that wide: its look where it
    /// is bleached, stained and overgrown.
    TerrainCliffRow, "og.Terrain.cliff" {
        vertex_offset: u32,
        vertex_size: u32,
        vertex_count: u32,
        index_offset: u32,
        index_size: u32,
        index_count: u32,
        layer: u32,
        bed: f32,
        rise: f32,
        patch: f32,
        patchiness: f32,
        fade_r: f32,
        fade_g: f32,
        fade_b: f32,
        stain_r: f32,
        stain_g: f32,
        stain_b: f32,
        moss_r: f32,
        moss_g: f32,
        moss_b: f32,
    }
);

row!(
    /// One vertex of a cliff face: its position about the terrain's
    /// centre, its normal (octahedral, two i16s), its uv (metres along the face and up it), how
    /// wet, stained, bleached and overgrown it is, a byte each, and what
    /// its bed's rock multiplies the layer's colour by, a byte each and 128
    /// for one, under a byte that is 1 (0: nothing).
    TerrainCliffVertexRow, "og.Terrain.cliffVertex" {
        x: f32,
        y: f32,
        z: f32,
        normal: u32,
        u: f32,
        v: f32,
        aged: u32,
        tint: u32,
    }
);

/// The terrain blob: `meta`, `tiles` with their LZ4'd heights in
/// `heights` and control texels in `control`, `layers` naming textures in
/// `strings`, a generated terrain's water: `rivers`, `lakes`,
/// `lake_vertices` and `lake_indices` (raw little-endian u32s), and its
/// cliffs: `cliffs`, with the meshopt streams of `cliff_vertices` and
/// `cliff_indices`.
pub struct Terrain;
impl BlobKind for Terrain {
    const NAME: &'static str = "og.Terrain";
    fn schemas() -> Vec<Schema> {
        vec![
            TerrainMeta::schema(),
            TerrainTileRow::schema(),
            TerrainLayerRow::schema(),
            TerrainRiverRow::schema(),
            TerrainLakeRow::schema(),
            TerrainLakeVertexRow::schema(),
            TerrainCliffRow::schema(),
            TerrainCliffVertexRow::schema(),
        ]
    }
}

/// Canonical asset ID for the persisted `og.WorldSemantics` of `terrain_id`.
pub fn world_semantics_id(terrain_id: &str) -> String {
    format!("{terrain_id}#semantics")
}

// ── phase 4: environment maps ────────────────────────────────────────────

row!(
    /// The root of an environment map blob (a typed environment declaration):
    /// og-render's `EnvironmentMapData` and what it was baked from.
    EnvironmentMeta, "og.EnvironmentMap" {
        /// Level 0's face size (a power of two) and the level count
        /// (og-render's `ENVIRONMENT_MAP_LEVELS`; level m is roughness
        /// `og_render_data::ibl::prefilter_roughness(m)`).
        size: u32,
        levels: u32,
        /// RGB9E5 texels in `texels` once inflated.
        texel_count: u32,
        /// The equirectangular source's size.
        source_width: u32,
        source_height: u32,
        /// The intensity and the turn about +y (degrees) baked in.
        intensity: f32,
        rotation: f32,
        /// GGX samples per texel of each prefiltered level (0: a KTX2's
        /// own prefiltered levels, `prefiltered true`, taken as they are).
        samples: u32,
        /// The sun taken out of the image (`sun extract`; og-render's
        /// `EnvironmentSun`): the unit direction towards it, its colour
        /// and its intensity (0: none).
        sun_x: f32,
        sun_y: f32,
        sun_z: f32,
        sun_r: f32,
        sun_g: f32,
        sun_b: f32,
        sun_intensity: f32,
        sun_angular_size: f32,
        /// Authored LDR background face size, independent of lighting,
        /// with box mips down to 1×1 in `background`; 0: no authored chain.
        background_size: u32,
    }
);

row!(
    /// One harmonic coefficient of the irradiance over pi (og-render's
    /// `EnvironmentMapData::irradiance`), nine in order.
    EnvironmentShRow, "og.EnvironmentMap.sh" {
        r: f32,
        g: f32,
        b: f32,
    }
);

/// The environment map blob: `meta`, `texels` (zlib'd RGB9E5) and `irradiance`.
pub struct EnvironmentMap;
impl BlobKind for EnvironmentMap {
    const NAME: &'static str = "og.EnvironmentMap";
    fn schemas() -> Vec<Schema> {
        vec![EnvironmentMeta::schema(), EnvironmentShRow::schema()]
    }
}

// ── phase 3: streaming groups ────────────────────────────────────────────

row!(
    /// The root of a streaming group's pack (`cooked/stream/<group>.ogb`):
    /// the cooked files of the group's assets, one download.
    StreamPackMeta, "og.StreamPack" {
        files: u32,
    }
);

row!(
    /// One file of a pack: its path under `cooked/` (a range of `names`)
    /// and its bytes (a range of `data`, 16-aligned).
    StreamFileRow, "og.StreamPack.file" {
        name_at: u32,
        name_len: u32,
        data_at: u32,
        data_len: u32,
    }
);

/// A streaming group's pack: `meta`, `files` naming ranges of `names` and
/// `data`.
pub struct StreamPack;
impl BlobKind for StreamPack {
    const NAME: &'static str = "og.StreamPack";
    fn schemas() -> Vec<Schema> {
        vec![StreamPackMeta::schema(), StreamFileRow::schema()]
    }
}
