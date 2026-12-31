use super::*;

// ── scene ────────────────────────────────────────────────────────────────

row!(
    /// The root of a scene blob.
    SceneMeta, "og.Scene" {
        entity_count: u32,
        component_count: u32,
        ref_count: u32,
        name_offset: u32,
        name_len: u32,
    }
);

row!(
    /// One entity in document order (a parent precedes its children).
    EntityRow, "og.SceneEntity" {
        name_offset: u32,
        name_len: u32,
        parent: u32,
        /// The `refs` entry this entity instantiates (a model), or [`NONE`].
        instance: u32,
    }
);

row!(
    /// An asset the scene references, by asset id.
    RefRow, "og.SceneRef" {
        id_offset: u32,
        id_len: u32,
    }
);

row!(
    /// One component table: `c.<name>` holds rows of `u32` entity index then
    /// the packed fields of `s.<name>` (the schema JSON).
    ComponentRow, "og.SceneComponent" {
        name_offset: u32,
        name_len: u32,
        layout_hash_lo: u32,
        layout_hash_hi: u32,
        rows: u32,
        /// 1 when the cook had no schema for the type and inferred one from the text.
        inferred: u32,
    }
);

row!(
    /// Where one entity came from (the optional `prefabs` table, one row
    /// per entity in entity order, present when any entity was placed
    /// from a prefab): `prefab` is its `prefab_refs` entry (the prefab
    /// placed, the outermost for a nested one) or [`NONE`] for an
    /// authored entity, `node` its index in that prefab's own table and
    /// `root` the entity index of its instance's root.
    PrefabRow, "og.ScenePrefab" {
        prefab: u32,
        node: u32,
        root: u32,
    }
);

row!(
    /// A sub-scene placed under an entity (the optional `subscenes` table,
    /// one row per entity with a `scene "<id>"` line, in entity order):
    /// `entity` is the entity's index and `scene` its `subscene_refs`
    /// entry, the placed scene's asset id. The placed scene stays its own
    /// blob (it is not flattened): the runtime spawns it under the entity,
    /// with it or, for a streaming cell (`og.StreamCell`), when the cell
    /// loads.
    SubsceneRow, "og.SceneSubscene" {
        entity: u32,
        scene: u32,
    }
);

row!(
    /// Where an entity is declared (the optional `lines` table, one row
    /// per entity in entity order, written outside a publish cook): the
    /// 1-based line of its `entity` in the scene's text, or for a node an
    /// instance placed from a prefab the instance's own line; 0 for none.
    /// What the probe answers as a scene entity's source
    /// (`content/scenes/main.ts:12`) on every host, with no source text to read.
    SceneLineRow, "og.SceneLine" {
        line: u32,
    }
);

row!(
    /// Binary content-binding row (`bindings_bin` section) replacing runtime JSON
    /// parsing of asset references on entities and resources.
    SceneBindingRow, "og.SceneBinding" {
        /// Entity index, or [`NONE`] for a resource binding.
        entity: u32,
        record_offset: u32,
        record_len: u32,
        field_offset: u32,
        field_len: u32,
        value_offset: u32,
        value_len: u32,
        /// 0 = direct asset ref string, 1 = JSON value payload.
        kind: u32,
    }
);

/// The scene blob. A prefab's blob is one too (manifest type
/// `og.Scene`), its entities all linked to it.
pub struct Scene;
impl BlobKind for Scene {
    const NAME: &'static str = "og.Scene";
    fn schemas() -> Vec<Schema> {
        vec![
            SceneMeta::schema(),
            EntityRow::schema(),
            RefRow::schema(),
            ComponentRow::schema(),
            SceneBindingRow::schema(),
        ]
    }
}

/// Reads `len` bytes at `offset` of a string pool.
pub fn pool_str(pool: &[u8], offset: u32, len: u32) -> Option<&str> {
    let start = offset as usize;
    pool.get(start..start.checked_add(len as usize)?)
        .and_then(|b| std::str::from_utf8(b).ok())
}

// ── animation ────────────────────────────────────────────────────────────

row!(
    /// The root of an animation blob (`<model>#anim`): a glTF's skeleton
    /// (every node, in the model blob's order), skins, clips resampled at a
    /// fixed rate, the skinned primitives' joint streams and the morph
    /// targets, each primitive indexed as in the model blob.
    AnimMeta, "og.Animation" {
        node_count: u32,
        skin_count: u32,
        joint_count: u32,
        clip_count: u32,
        channel_count: u32,
        event_count: u32,
        skin_stream_count: u32,
        morph_count: u32,
        /// Nodes hidden at rest (`hidden`: glTF `KHR_node_visibility`).
        hidden_count: u32,
        /// Imported humanoid rig asset ID, empty for automatic detection.
        rig_offset: u32,
        rig_len: u32,
    }
);

row!(
    /// Imported humanoid role (HUMAN_BONES index) and its topologically sorted node.
    HumanBoneRow, "og.AnimHumanBone" {
        bone: u32,
        node: u32,
    }
);

/// VRMC_node_constraint 1.0 operations.
pub mod node_constraint {
    pub const ROTATION: u32 = 0;
    pub const ROLL: u32 = 1;
    pub const AIM: u32 = 2;
}

row!(
    /// One node's rotation driver, in dependency order. Indices are into `nodes`.
    NodeConstraintRow, "og.AnimNodeConstraint" {
        node: u32,
        source: u32,
        kind: u32,
        /// Signed X/Y/Z = ±1/2/3 for aim, positive for roll, zero for rotation.
        axis: i32,
        weight: f32,
    }
);

row!(
    /// A bone that lifts with its child: `node` turns by `share` of `source`'s
    /// swing away from its rest direction (x, y, z), both in `node`'s parent's
    /// frame, as `up` is, less what the pose already turned it.
    FollowRow, "og.AnimFollow" {
        node: u32,
        source: u32,
        share: f32,
        x: f32,
        y: f32,
        z: f32,
        up_x: f32,
        up_y: f32,
        up_z: f32,
    }
);

/// [`JointShapesRow::kind`] values.
pub mod joint_shapes {
    /// Radians about (x, y, z) from rest, ascending.
    pub const ANGLES: u32 = 0;
    /// Where the bone's rest direction (x, y, z) points.
    pub const DIRECTIONS: u32 = 1;
    /// Samples a joint has at most.
    pub const MOST: usize = 18;
}

row!(
    /// Morph targets sampled over one joint's pose: target `target_first + i`
    /// of glTF mesh `mesh` has its full weight at sample `i` of
    /// `shape_samples` (three f32 each; an angle is the first).
    JointShapesRow, "og.AnimJointShapes" {
        node: u32,
        mesh: u32,
        kind: u32,
        x: f32,
        y: f32,
        z: f32,
        target_first: u32,
        sample_first: u32,
        sample_count: u32,
    }
);

row!(
    /// A glTF skin: a range of `joints` (and of `inverse_binds`, 16 floats each).
    SkinRow, "og.AnimSkin" {
        joint_first: u32,
        joint_count: u32,
        /// glTF `skin.skeleton` as a node index, or [`NONE`].
        skeleton: u32,
        name_offset: u32,
        name_len: u32,
    }
);

row!(
    /// Recorded hip headings in radians, partner offset in the lead's frame
    /// (m) and in-place travel in recording axes (m/s). Zero scale: absent.
    ClipPlacement, "og.ClipPlacement" {
        scale: f32,
        start_yaw: f32,
        relative_yaw: f32,
        offset_x: f32,
        offset_z: f32,
        velocity_x: f32,
        velocity_z: f32,
    }
);

row!(
    /// A clip: `frames` samples per channel at `rate` Hz from 0 to `duration`
    /// (the last at `duration`); `source_rate` is 1 / the source's smallest key interval.
    ClipRow, "og.AnimClip" {
        name_offset: u32,
        name_len: u32,
        duration: f32,
        rate: f32,
        source_rate: f32,
        frames: u32,
        channel_first: u32,
        channel_count: u32,
        event_first: u32,
        event_count: u32,
    }
);

/// [`ChannelRow::path`] values (`og_anim::ChannelPath::code`).
pub mod path {
    pub const TRANSLATION: u32 = 0;
    pub const ROTATION: u32 = 1;
    pub const SCALE: u32 = 2;
    pub const WEIGHTS: u32 = 3;
    /// One lane, 0 hidden or 1 visible, STEP (`OG_animation_visibility`).
    pub const VISIBILITY: u32 = 4;
}

/// [`ChannelRow::interpolation`] values: the source sampler's.
pub mod interpolation {
    pub const LINEAR: u32 = 0;
    pub const STEP: u32 = 1;
    pub const CUBICSPLINE: u32 = 2;
}

row!(
    /// One channel of a clip's `frames` samples, held as its `codec` says
    /// (og-anim's `cooked::anim_codec`): `frames × lanes` floats of `samples` from
    /// `sample_offset` (f32), one sample there (constant), or `keys`
    /// quantised keys in `packed` from `packed_offset` with their per-lane
    /// range in `samples` (quantised; the loader rebuilds every frame).
    ChannelRow, "og.AnimChannel" {
        node: u32,
        path: u32,
        /// The source sampler; STEP channels hold each sample, the others interpolate.
        interpolation: u32,
        lanes: u32,
        sample_offset: u32,
        /// og-anim's `cooked::anim_codec::codec`: 0 f32, 1 constant, 2 quantised.
        codec: u32,
        /// Kept keys: `frames` for f32, 1 for constant.
        keys: u32,
        /// Quantised: the first u16 of `packed`.
        packed_offset: u32,
    }
);

row!(
    /// A named marker of clip `clip` (from the glTF animation's
    /// `extras."og.events"` or the import settings).
    EventRow, "og.AnimEvent" {
        clip: u32,
        time: f32,
        name_offset: u32,
        name_len: u32,
    }
);

row!(
    /// The skin attributes of one skinned model primitive, per cooked vertex
    /// (the model blob's order): joints `u16 x 4`, weights `u16 x 4` (unorm,
    /// summing to 65535), meshopt-encoded at stride 16 in `skin_data`.
    SkinStreamRow, "og.AnimSkinStream" {
        primitive: u32,
        mesh: u32,
        vertex_count: u32,
        data_offset: u32,
        data_size: u32,
    }
);

row!(
    /// The morph targets of one model primitive, sparse: per target (in
    /// glTF order) only the vertices it moves, each a position delta `i16 x 3`
    /// then a normal delta `i16 x 3` or two padding bytes if `normals` is 0.
    /// One meshopt stream
    /// of every target's moved vertices in `morph_data`
    /// (`data_offset`/`data_size`, `moved` elements), and their vertex
    /// indices (u32, ascending per target) as one meshopt stream at stride
    /// 4 (`index_offset`/`index_size`). The index stream ends with `copies`
    /// pairs (destination, source) sharing all targets across split vertices.
    /// Unlisted vertices have zero deltas.
    MorphRow, "og.AnimMorph" {
        primitive: u32,
        mesh: u32,
        vertex_count: u32,
        target_first: u32,
        target_count: u32,
        normals: u32,
        data_offset: u32,
        data_size: u32,
        /// Moved vertices over every target (the streams' element count).
        moved: u32,
        index_offset: u32,
        index_size: u32,
        copies: u32,
    }
);

row!(
    /// A morph target's name (glTF `mesh.extras.targetNames`; empty when
    /// unnamed), its default weight (`mesh.weights`) and its range of its
    /// morph's moved vertices (`moved_first`, `moved_count`).
    TargetRow, "og.AnimTarget" {
        name_offset: u32,
        name_len: u32,
        default_weight: f32,
        moved_first: u32,
        moved_count: u32,
        /// Multiply signed codes by the corresponding step to recover deltas.
        position_step: f32,
        normal_step: f32,
    }
);

/// The animation blob.
pub struct Animation;
impl BlobKind for Animation {
    const NAME: &'static str = "og.Animation";
    fn schemas() -> Vec<Schema> {
        vec![
            AnimMeta::schema(),
            NodeRow::schema(),
            HumanBoneRow::schema(),
            NodeConstraintRow::schema(),
            FollowRow::schema(),
            JointShapesRow::schema(),
            SkinRow::schema(),
            ClipPlacement::schema(),
            ClipRow::schema(),
            ChannelRow::schema(),
            EventRow::schema(),
            SkinStreamRow::schema(),
            MorphRow::schema(),
            TargetRow::schema(),
        ]
    }
}

// ── effects ──────────────────────────────────────────────────────────────

row!(
    /// The root of a colour lookup table blob (a `.cube` file).
    LutMeta, "og.Lut" {
        /// The table's side (og-render's LUT_SIZE, 32).
        size: u32,
    }
);

/// The colour LUT blob: `rgba` holds size³ RGBA8 texels, red fastest.
pub struct Lut;
impl BlobKind for Lut {
    const NAME: &'static str = "og.Lut";
    fn schemas() -> Vec<Schema> {
        vec![LutMeta::schema()]
    }
}

row!(
    /// Native particle fields and their typed resource table.
    EmitterMeta, "og.ParticleEmitter" {
        /// Bytes of native fields in `data`.
        data_bytes: u32,
    }
);

row!(
    /// Native effect material fields and their typed resource table.
    EffectMeta, "og.EffectMaterial" {
        /// Bytes of native fields in `data`.
        data_bytes: u32,
    }
);

row!(
    /// Native composed effect timeline, events and elements.
    VfxMeta, "og.Vfx" {
        /// Bytes of native fields in `data`.
        data_bytes: u32,
    }
);

row!(
    /// The root of a checked style layer.
    PackMeta, "og.UiPack" {
        /// Bytes of the native layer in `data`.
        data_bytes: u32,
    }
);

/// Native layer fields; asset references are canonical cooked identities.
pub struct Pack;
impl BlobKind for Pack {
    const NAME: &'static str = "og.UiPack";
    fn schemas() -> Vec<Schema> {
        vec![PackMeta::schema()]
    }
}

row!(
    /// The root of a checked UI layout (`file.layout`, `@layouts/*`).
    LayoutMeta, "og.UiLayout" {
        /// Bytes of the native layout in `data`.
        data_bytes: u32,
    }
);

/// Native UI layout fields, flattened across `extends` at cook time.
pub struct UiLayout;
impl BlobKind for UiLayout {
    const NAME: &'static str = "og.UiLayout";
    fn schemas() -> Vec<Schema> {
        vec![LayoutMeta::schema()]
    }
}

row!(
    /// A checked file.shader declaration, with no author text in the blob.
    ShaderMeta, "og.MaterialShader" {
        code_bytes: u32,
        /// 0 hooks, 1 full lit, 2 full unlit, 3 sprite.
        mode: u32,
    }
);

row!(
    /// Ordered shader uniforms, shared by the three shader families.
    ShaderParamRow, "og.ShaderParam" {
        name_offset: u32, name_len: u32,
        components: u32,
        x: f32, y: f32, z: f32, w: f32,
    }
);

/// Material shader: WGSL `code`, parameter `names` and `params` rows.
pub struct Shader;
impl BlobKind for Shader {
    const NAME: &'static str = "og.MaterialShader";
    fn schemas() -> Vec<Schema> {
        vec![ShaderMeta::schema(), ShaderParamRow::schema()]
    }
}

row!(
    /// The root of a checked file.post declaration.
    PostMeta, "og.PostPass" {
        code_bytes: u32,
    }
);

/// Custom post pass: WGSL `code`, parameter `names` and `params` rows.
pub struct Post;
impl BlobKind for Post {
    const NAME: &'static str = "og.PostPass";
    fn schemas() -> Vec<Schema> {
        vec![PostMeta::schema(), ShaderParamRow::schema()]
    }
}

row!(
    /// The root of a checked file['ui-material'] declaration.
    UiMaterialMeta, "og.UiMaterial" {
        code_bytes: u32,
    }
);

/// Custom UI material: WGSL `code`, parameter `names` and `params` rows.
pub struct UiMaterial;
impl BlobKind for UiMaterial {
    const NAME: &'static str = "og.UiMaterial";
    fn schemas() -> Vec<Schema> {
        vec![UiMaterialMeta::schema(), ShaderParamRow::schema()]
    }
}

/// The effect material blob: `data` holds native fields and typed resource
/// identities, bound to the bundle's textures and shaders at load.
pub struct Effect;
impl BlobKind for Effect {
    const NAME: &'static str = "og.EffectMaterial";
    fn schemas() -> Vec<Schema> {
        vec![EffectMeta::schema()]
    }
}

/// The composed effect blob: `data` holds the native timeline, events and
/// elements (`crate::vfx`), decoded without an author parser.
pub struct Vfx;
impl BlobKind for Vfx {
    const NAME: &'static str = "og.Vfx";
    fn schemas() -> Vec<Schema> {
        vec![VfxMeta::schema()]
    }
}

/// The particle emitter blob: `data` holds native fields and typed resource
/// identities, bound to the bundle's textures at load.
pub struct Emitter;
impl BlobKind for Emitter {
    const NAME: &'static str = "og.ParticleEmitter";
    fn schemas() -> Vec<Schema> {
        vec![EmitterMeta::schema()]
    }
}
