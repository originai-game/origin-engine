//! Load cooked output: `og cook` turns content/**/*.ts and imported assets into cooked/ (.ogb blobs and the binary manifest cooked/bundle.ogb). The runtime reads only cooked/.
//! Paths are cooked asset ids: a canonical TS content id (`base/scenes/main`) or an importer's actual output id (`base/models/ship`). Every blob is checked against the manifest's type, type hash and cook stamp.
//! The bundle opens before GameDesc.scene spawns. Manifests and blobs may still be fetching: keep pending handles and query status before instantiating. Pending loads complete at tick boundaries.
#![og::module(
    load,
    core(gltf, font, emitter, texture, animation, rig, flipbook, tilemap, vfx)
)]

/// Lossless sampled scalar/vector lattice from a TS file.field declaration; x fastest, then y, then z, channels interleaved. No normalization or resampling.
pub struct FieldData {
    /// Positive sample counts along x, y, z.
    pub dimensions: Array<u32, 3>,
    /// One to four scalar channels per cell; units and meaning belong to the author.
    pub channels: u32,
    /// Coordinates of the first lattice sample.
    pub origin: Array<f32, 3>,
    /// Positive distance between samples on each axis, in authored coordinate units.
    pub spacing: Array<f32, 3>,
    /// Finite samples; dimensions product times channels, at most 16,777,216 scalars.
    pub values: Float32Array,
}

/// Read a cooked file.field lattice by its canonical module/content ID without allocating world or GPU handles.
#[og::returns("Refused if missing, not resident, not a field, stale or invalid.")]
pub fn field(
    /// The world whose bundle holds the field.
    world: World,
    /// The field's canonical module/content ID, such as base/fields/wind.
    path: String,
) -> Result<FieldData> {
}

/// A loaded bundle, scene or glTF asset.
#[og::handle]
pub struct Asset;

/// A cooked font: its file, which text is laid out and rastered from at the size it is drawn, or an icon set.
#[og::handle]
pub struct Font;

/// A cooked sound: QOA-encoded PCM the audio module plays.
#[og::handle]
pub struct Sound;

/// A cooked texture array: same-sized layers uploaded as one 2D-array texture (og.load.textureArray).
#[og::handle]
pub struct TextureArray;

/// A TextureArray handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = TextureArray)]
pub struct TextureArray;

/// An Asset handle field.
#[og::column(array = Uint32Array, stride = 2, value = Asset)]
pub struct Asset;

/// A Sound handle field.
#[og::column(array = Uint32Array, stride = 2, value = Sound)]
pub struct Sound;

/// A Font handle field (0 is none): a font og.load.font answered, kept for og.render.text or og.ui.configure.
#[og::column(array = Uint32Array, stride = 2, value = Font)]
pub struct Font;

/// Where a load is.
pub enum LoadStatus {
    /// Still loading.
    pending,
    /// Loaded; it can be instantiated.
    ready,
    /// Failed; og.load.error gives the reason.
    failed,
}

/// How to load a glTF, as three.js GLTFLoader options where they apply.
#[og::desc]
pub struct GltfDesc {
    /// Which glTF scene to instantiate.
    pub scene: u32,
    /// Whether the models instantiated from it cast shadows: world.instantiate and a scene's `model` line give their og.Model this castShadow. On when omitted; false turns it off. The flags belong to the asset: another og.load.gltf of the path answers the same handle and sets them again, for later models.
    #[og::default(true)]
    pub castShadow: bool,
    /// Whether the models instantiated from it receive shadows (og.Model.receiveShadow, as castShadow): on when omitted; false lights them as if unshadowed by every light.
    #[og::default(true)]
    pub receiveShadow: bool,
}

/// One placed primitive in the model's default scene. Repeated nodes and instances produce separate parts.
pub struct GltfPart {
    /// Mesh-local geometry; transform places it in model space.
    pub geometry: Geometry,
    /// This part's material.
    pub material: Material,
    /// Primitive-to-model placement, including node ancestors and instance transforms, or the skinned node's bind placement.
    pub transform: Matrix4,
}

/// A cooked model's shape in its own space (og.Model's frame before its og.Transform): the axes a principal-axis fit of its triangles finds, its length and its top surface along that length. Place and turn things on a model from these, never from hand measurements.
pub struct ModelShape {
    /// Its long axis, a unit vector, signed towards +Z (else +X): a whale's or a ship's nose-to-tail line, either way round.
    pub forward: Vector3,
    /// Of the other two axes the one nearest +Y, signed upward.
    pub up: Vector3,
    /// The middle of its length on the area-weighted centre line: where `top` heights are measured from.
    pub centre: Vector3,
    /// Its extent along forward.
    #[og::unit(m)]
    pub length: f32,
    /// Its top surface's height above `centre` along up at 16 evenly spaced stations along forward, from the back (forward's least) to the front, each at the middle of its sixteenth: where a line down the centre line first meets the surface, else the highest point of that slice.
    pub top: List<f32>,
}

/// What a loaded glTF holds.
pub struct GltfInfo {
    /// How many scenes it has.
    pub scenes: u32,
    /// Mesh-local geometries, without node placement. Use parts to read each placement in model space.
    pub geometries: List<Geometry>,
    /// Placed primitives in the default scene, in draw order.
    pub parts: List<GltfPart>,
    /// Its materials, in the order its parts first use them (a material no part uses is not here).
    pub materials: List<Material>,
    /// Each of `materials`' name in the source model, by the same index; empty for one without a name. Pick a material by what the modeller called it, not by its place: `info.materials[info.materialNames.indexOf("window-glow")]`.
    pub materialNames: List<String>,
    /// Its material variants' names (KHR_materials_variants), in glTF order: og.Model.variant draws an instance with one, by its index here. Empty for a model without variants.
    pub variants: List<String>,
    /// How many punctual lights (KHR_lights_punctual) its default scene has: world.instantiate and a scene's `model` line spawn each as a child entity of the model's, with an og.PointLight, og.SpotLight or og.DirectionalLight at its node's place, converted from glTF's units.
    pub lights: u32,
    /// Its shape facts from the cook; null for an uncooked load (og.load.gltfData) or a model without triangles.
    pub shape: Option<ModelShape>,
    /// Its clip names, in glTF order, from the model's `#anim` blob (empty for a model without clips): a skinned glTF's animations, an animated `.vox`'s `frames` or `voxClip` names. og.load.animation answers the same clips with their ClipAsset handles and durations, and og.anim.clip finds one by name.
    pub animations: List<String>,
}

/// An open cooked bundle.
pub struct BundleInfo {
    /// The cooked directory it was opened from.
    pub path: String,
    /// Source assets it holds.
    pub assets: u32,
    /// Cooked outputs (blobs) it holds.
    pub outputs: u32,
}

/// A loaded font's metrics, in em units unless stated.
pub struct FontInfo {
    /// The family its file names, as a font-family list calls it; empty for an icon set.
    pub family: String,
    /// Its default weight (OS/2's weight class, 400 regular).
    pub weight: f32,
    /// Its variation axes' tags (wght, wdth, opsz …); empty for a static face.
    pub axes: List<String>,
    /// Ascender above the baseline.
    pub ascender: f32,
    /// Descender below the baseline (negative).
    pub descender: f32,
    /// Ascender minus descender plus the line gap.
    pub lineHeight: f32,
    /// The icons of an icon set (a `file.icons` declaration of SVGs cooked like a font for UiDesc.icons.font); 0 for a text font.
    pub icons: u32,
}

/// A loaded sound.
pub struct SoundInfo {
    /// Samples per second.
    #[og::unit(hz)]
    pub rate: u32,
    /// Interleaved channels.
    pub channels: u32,
    /// Samples per channel.
    pub frames: u32,
    /// Its length.
    #[og::unit(s)]
    pub seconds: f32,
    /// The chunks it was cooked in, the first included; 0 when it was cooked whole. A chunked sound is never resident whole: the engine reads its chunks from about half a second behind each playhead to four seconds ahead and drops the rest.
    pub chunks: u32,
}

/// What og.load.textureArray uploaded.
pub struct TextureArrayInfo {
    /// The array.
    pub array: TextureArray,
    /// Each layer's width in texels.
    pub width: u32,
    /// Each layer's height in texels.
    pub height: u32,
    /// Its layers, in the order the file lists them.
    pub layers: u32,
    /// Mip levels of each layer.
    pub levels: u32,
    /// The encoding on the GPU: `rgba8`, or the block format the device takes for its kind (`bc7`, `bc5`, `astc4x4`, `etc2`, `eacrg11`).
    pub format: String,
    /// Bytes it takes on the GPU, every level of every layer (counted in the frame's texture bytes).
    pub bytes: f64,
}

/// Draws a loaded glTF's default scene at the entity's world transform: every mesh node with its glTF material. Scene entities with a `model` line get one; world.instantiate of a glTF asset spawns one.
/// The glTF's materials are shared by every instance of it; `tint` and `flash` are this instance's own, carried with its transform to the lit shaders (one draw for every instance, whatever each shows), so one of a crowd can flash when struck.
#[og::component]
pub struct Model {
    /// The glTF asset.
    pub asset: Asset,
    /// A linear colour, 0 to 1 a channel, multiplied with every material's base colour on this instance only (white: as the glTF).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// A hit flash on this instance only: the lit colour mixed towards flashColor by this much (og.tween.flash fades it out).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub flash: f32,
    /// The flash's linear colour.
    #[og::default(1, 1, 1)]
    pub flashColor: Color,
    /// Every mesh of the model casts shadows, as Mesh.castShadow: drawn into the sun's cascades and the shadowed lights' maps. On by default, its blended and transmissive parts letting through their share of the light; false takes this instance out of every shadow pass. Set from GltfDesc.castShadow unless the scene gives the entity a `Model` table.
    #[og::default(true)]
    pub castShadow: bool,
    /// Every mesh of the model receives shadows, as Mesh.receiveShadow; false lights this instance as if unshadowed by every light. On by default. Set as castShadow is, from GltfDesc.receiveShadow or the scene's `Model` table.
    #[og::default(true)]
    pub receiveShadow: bool,
    /// Whether it is drawn, as Mesh.visible: false skips every draw of this instance (its meshes, its shadows) while it keeps its transform, its animation and its physics, so a ghost car or a pickup waiting to respawn is hidden without moving it away.
    #[og::default(true)]
    pub visible: bool,
    /// Whether the hair a file.model human grows is drawn, on this instance only: false under a helmet or a hood.
    #[og::default(true)]
    pub hair: bool,
    /// This instance's level of detail bias, multiplied with RenderSettings.lodBias: the renderer draws the coarsest cooked level whose error covers less than a pixel at the model's distance. Above 1 keeps detail farther, below 1 drops it sooner; 0 always draws the full mesh.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub lodBias: f32,
    /// Three.js layers of every mesh of the model, as Mesh.layers.
    #[og::default(1)]
    pub layers: u32,
    /// How much og.Wind sways this instance: 0 still, 1 as it blows. -1 (the default) takes 1 for a plant the cook grew and 0 for every other model, and 0 for all of them in a 2D world or one og.Stylise or og.MaterialStyle restyles without og.MaterialStyle.toon; write 0 to keep a plant still, a felled one say. Its trunk bends about the model's origin in the wind field every vegetation reads (gusts, og.WindMotor pushes, trampling), and its branches and leaves swing about the pivots and anchors its cook gave them at their own frequencies (a model made without them bends as one trunk, by its height over its top); its shadow and depth move with it. Drawn by the clustered (meshlet) path: where the device has no compute, or the model is unclustered, it keeps still. Visual only: the simulation never reads it, and a tick sways the same on every run.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
    /// Part of its scene's baked lighting: og bake lightmaps traces the light arriving at it into the scene's lightmap, and while the bake matches the scene it takes its ambient light from there (its lights' direct light still drawn every frame, a static one's excepted). Unbaked, it draws as any model.
    pub r#static: bool,
    /// The glTF material variant this instance draws (KHR_materials_variants), an index into GltfInfo.variants: every mesh the variant maps takes its material, the others keep theirs, on this instance only. -1 draws the glTF's own materials; an index past the model's variants does too.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub variant: i32,
    /// Whether its foot blends into the ground it stands in, as Mesh.seam: auto (the default) blends what stands still. Set join on a model of rock, which nothing else tells from any other, for it to run into the rocks it touches.
    #[og::default(auto)]
    pub seam: SeamMode,
}

/// Open another cooked bundle and register its streaming groups, including cell groups. Loads and group residency use that bundle once ready. A group name already declared by another open bundle fails the open, naming both bundles.
/// Scene, sub-scene and model dependencies resolve from their own bundle first, with loads cached per bundle and path. An id absent there falls back to the boot bundle, then ready bundles in open order. Direct og.load calls use that fallback order.
#[og::returns(
    "The bundle's handle: ready or failed at the call when the host has its manifest (natively always), else pending until a tick boundary. og.load.completions journals the tick, so a replay opens it at the same one."
)]
pub fn bundle(
    /// The world that owns the asset.
    world: World,
    /// The cooked directory, relative to the project (or the page), such as `dlc/cooked`.
    path: String,
) -> Result<Asset> {
}

/// What an open bundle holds.
#[og::returns("Refused for a pending, failed or non-bundle asset.")]
pub fn bundleInfo(
    /// The world that owns the asset.
    world: World,
    /// A bundle handle; the game's own bundle is og.load.bundle's first answer, also given by `defaultBundle`.
    asset: Asset,
) -> Result<BundleInfo> {
}

/// How far a load has arrived (og.load.progress).
pub struct LoadProgress {
    /// Where it is.
    pub status: LoadStatus,
    /// Bytes received so far of what it fetches (a bundle: its manifest).
    #[og::unit(bytes)]
    pub received: f64,
    /// Bytes it fetches in all, once the host knows (0 before the first response).
    #[og::unit(bytes)]
    pub bytes: f64,
    /// received over bytes, 0 to 1; 1 once ready, 0 when failed or not known yet.
    #[og::min(0)]
    #[og::max(1)]
    pub fraction: f32,
}

/// How far a load has arrived: a bundle og.load.bundle opened, or any handle (a cooked load answers ready at once). Answered from what the host has received, for a loading screen; natively a read completes at once.
#[og::returns("Refused for a handle that is not alive.")]
pub fn progress(
    /// The world that owns the asset.
    world: World,
    /// The handle.
    asset: Asset,
) -> Result<LoadProgress> {
}

/// The game's own bundle, opened before the first tick from `cooked/`.
#[og::returns(
    "Refused when cooked/ was missing or unreadable; the reason names the path. Dev, run, build and test prepare content automatically."
)]
pub fn defaultBundle(
    /// The world that owns the asset.
    world: World,
) -> Result<Asset> {
}

/// Load a cooked glTF (.gltf or .glb), as three.js GLTFLoader.load: its meshes, materials and textures join the renderer once.
/// A MagicaVoxel `.vox` cooks to a glTF and loads here too, its frames as clips og.AnimationPlayer plays; its import settings size and place it.
/// A material the model marks `doubleSided` draws both faces, the back lit with its normal flipped, wherever a back can be seen: an alpha-masked or blended material, or one on a mesh with an open edge (a card, a fence, a roof sheet, a cloak). A closed opaque shell draws its front alone, which looks the same. A leaf, lit through from behind, is a material with KHR_materials_diffuse_transmission.
#[og::aliases("load a 3D model, model loader, GLTFLoader, glb, gltf model, import a mesh")]
#[og::returns(
    "The handle, or why it was refused (an uncooked path, a cook stamp mismatch, no open bundle)."
)]
pub fn gltf(
    /// The world that owns the asset.
    world: World,
    /// The asset id, such as `base/models/ship`.
    path: String,
    /// Scene and shadow options.
    desc: GltfDesc,
) -> Result<Asset> {
}

/// Load a cooked file.scene declaration. world.instantiate spawns its entities: depth first, parents before children, each component table matched to a registered component by its reflected name and migrated field by field; a field the scene lacks keeps its default, one the component lacks is dropped with a warning. Typed content references load through their registered columns.
#[og::returns(
    "The stable handle, pending while its blob is fetched. Query status; error gives a failed load's reason."
)]
pub fn scene(
    /// The world that owns the asset.
    world: World,
    /// The scene's canonical content id, such as `base/scenes/main`.
    path: String,
) -> Result<Asset> {
}

/// Load a cooked file.prefab declaration: one entity tree authored once and placed many times. world.instantiate spawns it as it spawns a scene, its root under the desc's root entity, each entity unnamed (place a prefab many times without name clashes) and carrying an og.PrefabLink. A scene places one with an entity's prefab: ref('module/content-id'); the cook flattens it there.
#[og::returns("The prefab, or why not (not cooked, or not a prefab).")]
pub fn prefab(
    /// The world that owns the asset.
    world: World,
    /// The prefab's canonical content id, such as `base/prefabs/crate`.
    path: String,
) -> Result<Asset> {
}

/// Where an entity came from when it was placed from a prefab: a scene's `prefab` line (flattened by the cook) or world.instantiate of og.load.prefab's asset. The engine writes it as the entity spawns and never changes it; it is world state like any component (snapshots, restores, the hash). A world that never placed a prefab does not register it, so its saves and hash are as before.
#[og::component]
pub struct PrefabLink {
    /// The prefab placed (a prefab nested in another links to the outermost one placed). Loaded as og.load.prefab loads it.
    #[og::readonly]
    pub prefab: Asset,
    /// The entity's node: its index in the prefab's own entity table, depth first with parents first (0 is the prefab's root).
    #[og::readonly]
    pub node: u32,
    /// The instance's root entity (the root's own, for the root).
    #[og::readonly]
    pub root: Entity,
}

/// Load a cooked font for og.render.text, or an icon set for UiDesc.icons.font. Synchronous on both hosts: an ungrouped font-pack face must be in the cook's boot preload set. Undeclared paths are refused on both hosts, even if their bytes are resident; name them in game code or project.ts publish.keep and recook. Optional locale coverage uses og.i18n.
pub fn font(
    /// The world that owns the font.
    world: World,
    /// The font's asset id, such as `base/fonts/NotoSansSC`.
    path: String,
) -> Result<Font> {
}

/// A loaded font's metrics.
#[og::returns("Refused for a dead font.")]
pub fn fontInfo(
    /// The world that owns the font.
    world: World,
    /// The font.
    font: Font,
) -> Result<FontInfo> {
}

/// Load a cooked sound for the audio module by its content id. A `.wav`, `.mp3`, `.ogg` (Vorbis) or `.flac` file under assets/ is declared first: `file.import({ kind: "sound", source: "assets/audio/theme.mp3" })` in content/sounds/theme.ts is `base/sounds/theme` (procedural `file.sfx` declarations likewise). og cook decodes each to 16-bit PCM and encodes it to QOA (or to the `codec` it names), so every format plays, streams and loops the same.
/// A long sound can be cooked in chunks that follow the playheads (SoundInfo.chunks), so it is never resident whole; it plays sample for sample as the whole file would. A sound cooked in chunks cannot join a streaming group.
pub fn sound(
    /// The world that owns the sound.
    world: World,
    /// The sound's content id, such as `base/sounds/blip`.
    path: String,
) -> Result<Sound> {
}

/// Load a sound and every take cooked beside it (a `file.sfx` declaration's `variants`), in take order: the list og.AudioEvent.sounds takes, so each play picks a different take of the same sound. A sound with no takes answers itself alone.
#[og::aliases(
    "sound variations, round robin, random container, footstep variants, impact variants, Wwise random container, FMOD multi instrument"
)]
#[og::returns("Refused as og.load.sound refuses the sound.")]
pub fn soundVariants(
    /// The world that owns the sounds.
    world: World,
    /// The sound's asset id, such as `base/sounds/step`.
    path: String,
) -> Result<List<Sound>> {
}

/// A colour lookup table for PostEffects.lut, from a cooked `.cube` file (Adobe/Resolve 3D LUT; other sizes are resampled to 32). Loaded once per path. One in a streaming group's pack loads once its group is resident (refused before, naming the group); while the group is unloaded PostEffects.lut grades nothing with it, and it comes back under the same handle.
#[og::returns("Refused for a content ID not declared in the bundle.")]
pub fn lut(
    /// The world whose renderer owns it.
    world: World,
    /// The asset id, such as `base/luts/warm`.
    path: String,
) -> Result<Lut> {
}

/// A prefiltered environment map for Environment.map, from a TS file.environment declaration (an equirectangular HDR/EXR or sRGB image, a KTX2 cube map, or six faces). The cook produces five GGX levels and nine diffuse irradiance harmonics; loading only uploads them. One in a streaming group's pack loads when its group is resident, and the sky lights the scene until then. Loaded once per path.
#[og::returns("Refused for a content ID not declared in the bundle or not an environment map.")]
pub fn environment(
    /// The world whose renderer owns it.
    world: World,
    /// The canonical content id, such as `base/env/studio`.
    path: String,
) -> Result<EnvironmentMap> {
}

/// The sun a cooked environment took out of its lighting image, for the DirectionalLight that puts it back. LDR panoramas extract by default; their intensity is a relative-radiance estimate from the clipped disc and circumsolar gradient, not measured lux. HDR sources integrate measured radiance.
pub struct EnvironmentSun {
    /// The world-space unit direction towards the sun: both the cook's rotation and the runtime rotation argument are applied.
    pub direction: Vector3,
    /// Its linear colour, the largest channel 1: DirectionalLight.color.
    pub color: Color,
    /// DirectionalLight.intensity units, including cooked and runtime intensity: assign directly. 0 for sun keep, no detected sun or an uncooked map. LDR estimates share the sky's relative linear-radiance scale, not calibrated lux.
    pub intensity: f32,
    /// The apparent disc diameter in radians (solid-angle equivalent diameter of the extracted region); 0 when none was found. An estimate for clipped LDR images.
    pub angularSize: f32,
}

/// The sun a cooked environment map holds apart from its image (sun: 'extract' in file.environment): the direction, colour and intensity to give a DirectionalLight, so the sun is counted once, casts shadows and leaves no speckle in rough reflections. An image's sun left in the map lights without shadows, and a DirectionalLight beside it adds the sun a second time.
#[og::returns(
    "Refused for a handle that is not an environment map, or one whose streaming group is not resident yet."
)]
pub fn environmentSun(
    /// The world whose renderer owns the map.
    world: World,
    /// A map og.load.environment answered.
    map: EnvironmentMap,
    /// The Environment.rotation in radians about +Y; applied here, not by the game.
    #[og::default(0)]
    rotation: f32,
    /// The Environment.intensity multiplier, applied here to the cooked sun, in the same scale as the map lighting.
    #[og::default(1)]
    intensity: f32,
) -> Result<EnvironmentSun> {
}

/// The Environment.rotation og.load.environmentSunRotation answered, and where the map's sun stands after it.
pub struct EnvironmentSunTurn {
    /// The Environment.rotation to set, in radians about +Y (-pi to pi); pass the same to og.load.environmentSun for the DirectionalLight.
    pub rotation: f32,
    /// The world-space unit direction towards the sun after the turn: og.load.environmentSun's direction at `rotation`.
    pub direction: Vector3,
    /// The sun's elevation above the horizon in radians, which is the map's own: a turn about +Y never changes it, so a sun lower or higher than wanted needs another sky.
    pub elevation: f32,
}

/// The Environment.rotation that puts a cooked map's sun at `azimuth` around a view direction, so a sky is turned by where its sun should be ("light from behind the camera's left") instead of by a hand-tuned angle. The answer is exact for the map's extracted sun (og.load.environmentSun at rotation 0); its elevation is the map's, reported in `elevation`.
#[og::host(false)]
#[og::returns(
    "Refused when og.load.environmentSun refuses the map, when the map holds no sun (its cook found none: the cook's report says why), when the sun stands straight overhead (no turn moves it), or when `view` is vertical."
)]
pub fn environmentSunRotation(
    /// The world whose renderer owns the map.
    world: World,
    /// A map og.load.environment answered, cooked with its sun extracted.
    map: EnvironmentMap,
    /// The direction the view looks, such as the camera's forward; only its horizontal part counts.
    view: Vector3,
    /// Where the sun stands around the view, in radians from straight ahead and positive to the view's right: 0 ahead (the subject backlit), pi behind the viewer (the subject lit from the front), -pi/2 to its left, -3pi/4 behind its left shoulder.
    azimuth: f32,
) -> Result<EnvironmentSunTurn> {
}

/// A particle emitter asset for ParticleSystem.emitter, from a cooked `file.particles` declaration: its shape, emission, motion, look, rendering (billboards, meshes or 2D sprites), collision, sub-emitters and events. Every line runs the same in compute and on the CPU path. The textures, texture array, mesh model, effect material and sub-emitters it names are loaded with it (a sub-emitter that fires its parent is refused); while the array's streaming group is not resident its systems draw nothing. Loaded once per path.
#[og::returns(
    "Refused for a path not in the bundle, or a texture, texture array, model or sub-emitter it cannot load."
)]
pub fn emitter(
    /// The world whose renderer owns it.
    world: World,
    /// The asset id, such as `base/fx/sparks`.
    path: String,
) -> Result<ParticleEmitter> {
}

/// An effect material for og.Trail.effect and og.Beam.effect, from a cooked `file.effect` declaration (referenced by emitters and composed effects): its textures, UV motion, erosion, fresnel and hook shader, loaded with it. Loaded once per path.
#[og::returns(
    "Refused for a path not in the bundle, not an effect, or a texture or shader it cannot load."
)]
pub fn effect(
    /// The world whose renderer owns it.
    world: World,
    /// The asset id, such as `base/fx/slash`.
    path: String,
) -> Result<EffectMaterial> {
}

/// A material shader for og.render.shaderMaterial, from a cooked TS file.shader declaration (its WGSL compiled by the cook for every back end): mode {kind:'hooks'} (the default) defines hooks of the lit shader; mode {kind:'full',lit:true|false} defines its own vertex and fragment entries over the binding contract, which the prepass and every shadow pass draw through too. Loaded once per path.
#[og::returns("Refused for a path not in the bundle or not a shader.")]
pub fn shader(
    /// The world whose renderer owns it.
    world: World,
    /// The canonical asset id, such as `base/shaders/dissolve`.
    path: String,
) -> Result<Shader> {
}

/// A custom post pass for PostEffects.custom, from a cooked TS file.post declaration: code (inline WGSL or input.text of a module-relative source) defining fn post(f: PostInput, p: Params) -> vec4<f32>, and up to eight params with name, kind (float|vec2|vec3|vec4|color), and optional default. The function reads previous(uv), scene_color(uv), depth(uv), normal(uv) and f.uv, f.pixel, f.size, f.time, and returns linear HDR colour. The cook compiles it for every back end. Loaded once per path.
#[og::returns("Refused for a path not in the bundle or not a post pass.")]
pub fn post(
    /// The world whose renderer owns it.
    world: World,
    /// The canonical asset id, such as `base/post/crt`.
    path: String,
) -> Result<Post> {
}

/// A custom UI material resource from a cooked TS file['ui-material'] declaration: code (inline WGSL or input.text of a module-relative source) defining fn material(m: MaterialInput, p: Params) -> vec4<f32>, and up to four params with name, kind (float|vec2|vec3|vec4|color), and optional default. The cook compiles it for every back end. Loaded once per path.
#[og::returns("Refused for a path not in the bundle or not a UI material.")]
pub fn uiMaterial(
    /// The world whose renderer owns it.
    world: World,
    /// The canonical asset id, such as `base/materials/materials/rarity`.
    path: String,
) -> Result<UiMaterial> {
}

/// Load a cooked texture for og.render.sprite and a document's `<img>`, as three.js TextureLoader.load.
/// Sources are PNG, JPEG or KTX2 files imported with `file.import({ kind: "texture", ... })`, and materials the cook makes (`file.surface`). A KTX2's `KTXorientation` and `KTXswizzle` are honoured: one that is not `rd` and `rgba` is decoded, flipped to rows top to bottom and swizzled, and cooked again; one that is (Basis ETC1S or UASTC, or RGBA8, of a colour or linear kind) is taken as it is.
#[og::aliases("image, picture, Texture2D, three.js TextureLoader, load a PNG, sprite image")]
pub fn texture(
    /// The world whose renderer owns the texture.
    world: World,
    /// The texture's asset id, such as `base/textures/stone`.
    path: String,
) -> Result<Texture> {
}

/// Load a cooked TS file['texture-array'] declaration as one 2D-array texture: 1..256 equally sized images, in declaration order, encoded for their kind. Each layer is also a texture, `<path>#layer<n>`. Repeated loads return the same array.
/// Sprites (SpriteDesc.array, og.Sprite.array) and 2D particle emitters draw from it, one draw per array. In a streaming group it loads once the group is resident (refused before, naming the group), draws nothing while the group is away and returns under the same handle.
#[og::returns(
    "Refused for a content ID not declared in the bundle, not a texture array, or layers that do not agree."
)]
pub fn textureArray(
    /// The world whose renderer owns the array.
    world: World,
    /// The array's canonical asset id, such as `base/tiles/ground`.
    path: String,
) -> Result<TextureArrayInfo> {
}

/// Load a cooked file.look TypeScript declaration by canonical content ID. Its name, extends (preset slugs or typed look refs), antialias and reflected resource patches bind a frame's art direction as data. The cook validates every field and flattens extends into a native binary payload. The textures, LUTs, palettes and environment map it names are loaded with it. Loaded once per ID.
#[og::returns(
    "Refused for a content ID not declared in the bundle or an asset it names that cannot load."
)]
pub fn look(
    /// The world whose renderer owns it.
    world: World,
    /// The canonical content id, such as `base/looks/main`.
    path: String,
) -> Result<Look> {
}

/// What a loaded look holds and sets.
#[og::returns("Refused for a look not loaded in this world.")]
pub fn lookInfo(
    /// The world that owns the look.
    world: World,
    /// The look.
    look: Look,
) -> Result<LookInfo> {
}

/// A colour palette for Stylise.palette, from a cooked `.hex` (one RRGGBB per line, as palette sites publish them) or GIMP `.gpl` file: up to 256 sRGB colours, in file order. Loaded once per path. One in a streaming group's pack loads once its group is resident; while the group is unloaded Stylise.palette quantises to no palette, and the palette comes back under the same handle.
#[og::returns("Refused for a content ID not declared in the bundle.")]
pub fn palette(
    /// The world whose renderer owns it.
    world: World,
    /// The asset id, such as `base/palettes/dusk`.
    path: String,
) -> Result<Palette> {
}

/// A loaded sound's format and length.
#[og::returns("Refused for a dead sound.")]
pub fn soundInfo(
    /// The world that owns the sound.
    world: World,
    /// The sound.
    sound: Sound,
) -> Result<SoundInfo> {
}

/// Where a load is.
pub fn status(
    /// The world that owns the asset.
    world: World,
    /// The handle.
    asset: Asset,
) -> LoadStatus {
}

/// Why a load failed.
#[og::returns("The reason, naming the fix; null unless the load failed.")]
pub fn error(
    /// The world that owns the asset.
    world: World,
    /// The handle.
    asset: Asset,
) -> Option<String> {
}

/// What a ready glTF holds.
#[og::returns("Refused for a pending, failed or non-glTF asset.")]
pub fn gltfInfo(
    /// The world that owns the asset.
    world: World,
    /// A ready glTF handle.
    asset: Asset,
) -> Result<GltfInfo> {
}

/// Load a cooked glTF's animation (its `<model>#anim` blob: the rig, the clips, the skin and morph streams) and register its skeleton and clips with og.anim. Loading the same model again answers the same handles.
/// Clips are cooked as f32 samples or, with `animation { compress true }` in the model's import settings, as quantised keys within a tolerance; either way every frame is rebuilt here and the clip plays as f32. Morph targets are cooked sparse.
#[og::returns(
    "Refused for an uncooked path, a model the cook wrote no `#anim` blob for (no skins, clips or morph targets), a cook stamp mismatch or an invalid rig."
)]
pub fn animation(
    /// The world whose animation owns the assets.
    world: World,
    /// The model's asset id, such as `base/models/walker` (a `#anim` suffix is accepted).
    path: String,
) -> Result<Animation> {
}

/// Load a cooked file.animgraph TS asset. Bindings map graph names to model clips; cook checks references and graph structure. Sprite graphs resolve sheet/rig clip names at playback. Repeated loads return the same handle.
#[og::returns(
    "Refused for an uncooked or unavailable path, invalid graph or missing bound animation clip."
)]
pub fn animgraph(
    /// The world whose animation owns the graph.
    world: World,
    /// Canonical graph ID, such as base/graphs/locomotion.
    path: String,
) -> Result<GraphAsset> {
}

/// Load a checked file.rig humanoid map for og.anim.retarget and og.anim.humanoid. Its native fields name the scheme, explicit bone overrides and optional ankle heights. Loading the same ID again answers the same handle.
#[og::returns("Refused for a content ID not declared in the bundle or a cook stamp mismatch.")]
pub fn rig(
    /// The world whose animation uses it.
    world: World,
    /// The canonical rig content ID, such as base/rigs/strider.
    path: String,
) -> Result<Rig> {
}

/// Load a cooked file.flipbook by canonical content ID and register its native sheet with og.flipbook. Author a texture ref with grid, frames or explicit atlas input, or animated GIF/WebP/APNG sources packed into <id>#sheet. array: true produces a texture array (FlipbookInfo.array), frame n drawn as layer n. A streaming sheet loads only when its group is resident; sprites draw nothing while it is away. Repeated loads return the same handles.
#[og::returns("Refused for a content ID not declared in the bundle or a texture it cannot load.")]
pub fn flipbook(
    /// The world whose animation and renderer own it.
    world: World,
    /// The sheet's canonical content ID, such as `base/sprites/hero`.
    path: String,
) -> Result<FlipbookInfo> {
}

/// Load a cooked map (a `file.tilemap`, a Tiled `.tmj` or an LDtk `.ldtk`), its tilesets and their textures. Loading the same path again answers the same handles.
#[og::returns(
    "Refused for a path not in the bundle, a missing tileset or texture, or a terrain its tileset lacks."
)]
pub fn tilemap(
    /// The world whose renderer and tilemaps own it.
    world: World,
    /// The map's asset id, such as `base/maps/room`.
    path: String,
) -> Result<TilemapInfo> {
}

/// Load cooked footage authored with file.video in content/**/*.ts, which og cook turns with ffmpeg into a clip (a texture array of its frames) or a stream (AV1, decoded as it plays) and its sound track. Either way it makes the video's Texture (VideoInfo.texture), which shows the frame its og.VideoPlayer is at, drawn like any texture by a material, an og.Sprite or a UI image. A stream fetches nothing here. Loading the same path again answers the same handles.
#[og::returns(
    "Refused for a content ID not declared in the bundle or not a video. Video preparation needs ffmpeg; og doctor names missing encoders."
)]
pub fn video(
    /// The world whose renderer and audio own it.
    world: World,
    /// The video's canonical asset id, such as `base/clips/intro` for content/clips/intro.ts.
    path: String,
) -> Result<VideoInfo> {
}

/// A loaded video's size, frames, rate, length, texture and sound.
#[og::returns("Refused for a handle og.load.video did not answer.")]
pub fn videoInfo(
    /// The world that loaded it.
    world: World,
    /// The video.
    video: Video,
) -> Result<VideoInfo> {
}

/// Load a timeline: a `file.timeline` declaration (the og.timeline module's file: duration, paths and tracks of keys), cooked with its caption files imported. Loaded once per path; play it with an og.Timeline whose asset is the handle, or `timeline:play:<name>` on the command channel.
#[og::returns(
    "Refused for a content ID not declared in the bundle or a file that is not a timeline."
)]
pub fn timeline(
    /// The world.
    world: World,
    /// The timeline's asset id, such as `base/timelines/intro`.
    path: String,
) -> Result<TimelineAsset> {
}

/// Load a composed effect: a `file.vfx` declaration (the og.vfx module's file), with every emitter, effect material, model, flipbook sheet and sound it names. Loaded once per path; play it with og.vfx.spawn or an og.Vfx whose asset is the handle.
#[og::aliases("load particle effect, load vfx, composed effect asset")]
#[og::returns(
    "Refused for a content ID not declared in the bundle, a file that is not a vfx, or an asset it names that will not load."
)]
pub fn vfx(
    /// The world.
    world: World,
    /// The effect's asset id, such as `base/fx/fireball-impact` or `base/fx/slash`.
    path: String,
) -> Result<VfxAsset> {
}

/// Load a cooked file.rig2d TS declaration by canonical content ID and its texture, and register it with og.skeleton2d. Authored fields, DragonBones exchange inputs and layered-art rigs cook directly to native data. Loading the same ID again answers the same handles.
#[og::returns("Refused for a content ID not declared in the bundle or a texture it cannot load.")]
pub fn rig2d(
    /// The world whose animation and renderer own it.
    world: World,
    /// The rig's canonical content ID, such as `base/rigs/hero`.
    path: String,
) -> Result<Rig2DInfo> {
}

/// The limits an uncooked load (og.load.imageData, og.load.gltfData, og.load.environmentData) is held to: content a player or a generator made is untrusted, so each limit is checked from the file's headers before anything is decoded, and a load over one is refused naming the limit, the value and the fix.
#[og::desc]
pub struct LoadBudget {
    /// The most bytes the source may have.
    #[og::default(33554432)]
    #[og::min(0)]
    #[og::unit(bytes)]
    pub bytes: f64,
    /// The most triangles a glTF's meshes may have, every primitive of every mesh.
    #[og::default(500000)]
    pub triangles: u32,
    /// The widest or tallest an image may be, in texels (the device's own limit lowers it further).
    #[og::default(4096)]
    pub textureSize: u32,
    /// How long a frame may spend on the engine's thread putting finished loads in place, in milliseconds; at least one load is put in place a frame, and decoding never runs on the engine's thread on the web.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(ms)]
    pub frameMs: f32,
}

/// How an uncooked image's texels are read, as a cooked texture's `kind`.
pub enum ImageKind {
    /// sRGB colour (albedo, UI art), sampled linear.
    color,
    /// Data stored linearly (masks, roughness).
    linear,
    /// sRGB colour sampled nearest (pixel art).
    pixel,
}

/// How og.load.gltfData reads a model.
#[og::desc]
pub struct GltfDataDesc {
    /// The limits it is held to.
    pub budget: LoadBudget,
}

/// How og.load.imageData reads an image.
#[og::desc]
pub struct ImageDataDesc {
    /// How its texels are read.
    pub kind: ImageKind,
    /// The limits it is held to.
    pub budget: LoadBudget,
}

/// A file of a content catalog's version: what og.load.data reads. A catalog is this game's content, published by its host in immutable versions; its content base is the host's (og run --content, the page's), never game code's.
#[og::desc]
pub struct CatalogEntry {
    /// The catalog, as the game names it (`world`): 1 to 64 of letters, digits, `.`, `_` and `-`.
    pub catalog: String,
    /// The version, as the host named it: 1 to 128 of letters, digits, `.`, `_` and `-`.
    pub version: String,
    /// The file within the version, as its manifest lists it (`index/small/3/-2.json`): `/`-separated, no empty, `.` or `..` part.
    pub path: String,
}

/// How og.load.data reads a file.
pub enum DataFormat {
    /// JSON: og.load.dataJson gives the value.
    json,
    /// Bytes as stored: og.load.dataBytes gives them.
    bytes,
}

/// Which catalog file og.load.data reads, and how.
#[og::desc]
pub struct DataDesc {
    /// The file.
    pub entry: CatalogEntry,
    /// How to read it.
    pub format: DataFormat,
    /// The limits it is held to: bytes alone.
    pub budget: LoadBudget,
}

/// How og.load.environmentData reads an HDR environment.
#[og::desc]
pub struct EnvironmentDataDesc {
    /// The prefiltered cube's face size at its sharpest level: a power of two from 64 to 2048 (and at most LoadBudget.textureSize), as a cooked environment's `size`.
    #[og::default(128)]
    pub size: u32,
    /// Multiplies the image, as a cooked environment's `intensity`.
    #[og::default(1)]
    #[og::min(0)]
    pub intensity: f32,
    /// The limits it is held to: bytes, and textureSize for the image's width and height.
    pub budget: LoadBudget,
}

/// What a ready uncooked environment holds.
pub struct EnvironmentInfo {
    /// The map, for Environment.map or Environment.blendTo, lit and drawn like a cooked one.
    pub map: EnvironmentMap,
    /// The image's width in pixels.
    pub width: u32,
    /// The image's height in pixels.
    pub height: u32,
    /// The prefiltered cube's face size.
    pub size: u32,
}

/// What a ready uncooked image holds.
pub struct ImageInfo {
    /// The texture: og.render.sprite, a document's `<img>` and material maps draw it like a cooked one.
    pub texture: Texture,
    /// Its width in texels.
    pub width: u32,
    /// Its height in texels.
    pub height: u32,
}

/// When a host-timed load finished: an uncooked load put in place or a runtime bundle opened. The journal a replay applies again (og.load.completions).
pub struct LoadCompletion {
    /// `uncooked` (og.load.imageData, gltfData, environmentData), `bundle` (og.load.bundle of another bundle, og.load.pack), `data` (og.load.data), `tile` (a tile og.terrain.streamTiles asked for, made ready) or `building` (one og.procgen.buildingLater asked for, made ready).
    pub kind: String,
    /// The load's number within its kind: 0 for the world's first, then one more for each.
    pub request: u32,
    /// The world's tick (world.tick) at the boundary it was put in place: the systems of that tick and every later one see og.load.status ready or failed.
    #[og::unit(ticks)]
    pub tick: f64,
    /// Whether it was ready (else failed).
    pub ok: bool,
    /// For `data`: the integrity of the bytes it read (`sha384-<base64>`); for an og.load.pack `bundle`: its cooked manifest's. A replay requires it again; absent otherwise.
    #[og::optional]
    pub integrity: String,
}

/// Load an image from bytes, uncooked, at run time: a PNG or JPEG a player drew, uploaded or a generator made. Its size, width and height are checked against the budget before it is decoded, off the engine's thread. The handle is pending until the image is in place, then ready (og.load.imageInfo gives its texture) or failed (og.load.error says why).
/// Completion is host input, applied at a tick boundary and journaled, so a replay puts it in place at the same tick. It is local to each session: an asset's status is not world state and is in no snapshot or hash. Free it with og.load.release.
#[og::returns(
    "The handle (pending), or why it was refused now: over the budget's bytes or textureSize, or not a PNG or JPEG."
)]
pub fn imageData(
    /// The world that owns the asset.
    world: World,
    /// A name for it in errors and dumps, such as `drawings/cat.png`.
    name: String,
    /// The file's bytes.
    bytes: Bytes,
    /// How to read it and its budget.
    desc: ImageDataDesc,
) -> Result<Asset> {
}

/// What og.load.imagePixels makes a texture of.
#[og::desc]
pub struct ImagePixelsDesc {
    /// Its width in texels.
    #[og::default(1)]
    #[og::min(1)]
    pub width: u32,
    /// Its height in texels.
    #[og::default(1)]
    #[og::min(1)]
    pub height: u32,
    /// width × height texels, r g b a each, rows from the top (og.procgen.plant's PlantImage is one of these).
    pub rgba: Uint8Array,
    /// How its texels are read: color (sRGB colour: a map, a leaf atlas), linear (data: a normal map, a mask) or pixel (sRGB, sampled nearest).
    pub kind: ImageKind,
    /// For a map its material cuts at alphaTest 0.5: how many pictures it holds along each side (1 for one; a plant's textures.leaves says its own). Its mips then keep the share of each picture the cut leaves, so thin leaves stay from a distance as a cooked material's do. 0 averages alpha alone, and they fade out.
    #[og::max(64)]
    pub cutout: u32,
}

/// What og.load.imagePixels made.
pub struct ImagePixelsInfo {
    /// The uncooked image: og.load.imageInfo describes it, og.load.release frees its texture.
    pub asset: Asset,
    /// Its texture: og.render.sprite, a document's `<img>` and material maps draw it like a cooked one.
    pub texture: Texture,
}

/// Make a texture of RGBA8 texels the game holds (og.procgen.plant's textures, a generator's or a painting's), at once: no file, no decode, no wait, so it is ready (and deterministic) at the call. It is an uncooked image like og.load.imageData's: its mips are made when it is uploaded (a box filter, colour in linear light, alpha as stored unless `cutout`), one of kind pixel is sampled nearest, and og.load.release frees it.
#[og::aliases("DataTexture, texture from pixels, texture from bytes, RGBA texture, raw image, Texture2D.SetPixels, ImageTexture.create_from_image")]
#[og::returns(
    "Refused for rgba that is not width × height × 4 bytes, or a side past the device's largest texture (RenderCapabilities.maxRenderTargetSize)."
)]
pub fn imagePixels(
    /// The world that owns the asset.
    world: World,
    /// A name for it in errors and dumps, such as `plants/oak-bark`.
    name: String,
    /// Its size, texels and how they are read.
    desc: ImagePixelsDesc,
) -> Result<ImagePixelsInfo> {
}

/// Load a glTF 2.0 model from bytes, uncooked, at run time: a .glb, or a .gltf whose buffers and images are data: URIs. Its size, triangles and image headers are checked against the budget at the call; then its images decode off the engine's thread and its primitives convert at tick boundaries. The handle is pending until the model is in place, then ready (world.instantiate spawns it, og.load.gltfInfo describes it) or failed (og.load.error says why).
/// It reads materials, nodes and scenes, without skins, animations or levels of detail.
/// Completion is host input, journaled as og.load.imageData's is. Free it with og.load.release.
#[og::returns(
    "The handle (pending), or why it was refused now: over the budget's bytes, triangles or textureSize, not a glTF 2.0, an image that is not a PNG or JPEG, or something the reader refuses by name."
)]
pub fn gltfData(
    /// The world that owns the asset.
    world: World,
    /// A name for it in errors and dumps, such as `creations/kite.glb`; its textures are `<name>#tex<n>`.
    name: String,
    /// The file's bytes.
    bytes: Bytes,
    /// Its budget.
    desc: GltfDataDesc,
) -> Result<Asset> {
}

/// Load an HDR environment from bytes, uncooked, at run time, for Environment.map: an equirectangular Radiance .hdr (or .exr where RenderCapabilities.exrDecode is true), twice as wide as tall. Its size is checked against the budget before it is decoded off the engine's thread; the renderer GGX-prefilters it on the GPU when it first draws with it. The handle is pending until the map is in place, then ready (og.load.environmentInfo) or failed (og.load.error); until then Environment lights by the sky.
/// Completion is host input, journaled as og.load.imageData's is. Free it with og.load.release.
#[og::returns(
    "The handle (pending), or why it was refused now: over the budget's bytes or textureSize, not twice as wide as tall, a size that is not a power of two from 64 to 2048, not a .hdr or .exr file, or an .exr where RenderCapabilities.exrDecode is false (the reason names it)."
)]
pub fn environmentData(
    /// The world that owns the asset.
    world: World,
    /// A name for it in errors and dumps, such as `uploads/sunset.hdr`.
    name: String,
    /// The file's bytes.
    bytes: Bytes,
    /// Its face size, intensity and budget.
    desc: EnvironmentDataDesc,
) -> Result<Asset> {
}

/// Read a file of a content catalog at run time: static, versioned content the game's host publishes (a world's index pages, a shared level), well past a store value's 64 KiB. The file is read from the host's content base against its version manifest's integrity; game code names no URL. The handle is pending, then ready (og.load.dataJson, og.load.dataBytes) or failed, og.load.error starting with its reason.
/// Completion is host input, journaled with its tick and integrity, so a replay reads the same bytes in at the same tick. og.load.release frees it.
#[og::returns(
    "The handle (pending), or why it was refused now: a malformed catalog, version or path."
)]
pub fn data(
    /// The world that owns the asset.
    world: World,
    /// The file and how to read it.
    desc: DataDesc,
) -> Result<Asset> {
}

/// The value of a ready og.load.data file read as `json`.
#[og::returns(
    "Refused while it is pending, when it failed (with its reason), when read as `bytes`, or for another kind of asset."
)]
pub fn dataJson(
    /// The world that owns the asset.
    world: World,
    /// A handle og.load.data answered.
    asset: Asset,
) -> Result<WireValue> {
}

/// The bytes of a ready og.load.data file read as `bytes`.
#[og::returns(
    "Refused while it is pending, when it failed (with its reason), when read as `json`, or for another kind of asset."
)]
pub fn dataBytes(
    /// The world that owns the asset.
    world: World,
    /// A handle og.load.data answered.
    asset: Asset,
) -> Result<Bytes> {
}

/// Open a cooked bundle a content catalog's version lists by name (its manifest's `packs`), read from the content base against the integrity the version lists. Once ready it is a runtime bundle as og.load.bundle opens: og.load.bundleInfo, its groups and cells, og.load.release to close it.
/// Completion is host input, journaled as a `bundle` with its tick and manifest integrity, so a replay opens the same pack at the same tick. og.load.error starts with its reason, as og.load.data's. A pack opening or open answers its handle.
#[og::returns(
    "The handle (pending), or why it was refused now: a malformed catalog, version or name."
)]
pub fn pack(
    /// The world that owns the asset.
    world: World,
    /// The pack: its catalog, version, and its name as `path`.
    entry: CatalogEntry,
) -> Result<Asset> {
}

/// A ready uncooked environment's map and sizes.
#[og::returns(
    "Refused while it is pending (say so), when it failed (with its reason) or for another kind of asset."
)]
pub fn environmentInfo(
    /// The world that owns the asset.
    world: World,
    /// A handle og.load.environmentData answered.
    asset: Asset,
) -> Result<EnvironmentInfo> {
}

/// Free an uncooked load's memory, cancelling it if pending; its handle then answers failed, naming the release. Releasing again does nothing. Close an idle runtime bundle after its groups unload and live references are gone. In a system the close waits for the next tick boundary; between ticks it can finish at once. Refusal leaves it open with status failed and error starting 'bundle release refused:'; remove them and retry. Success answers failed, naming the release. Closing changes no world hash, events or completion journal, and frees its terrains, navmeshes, behaviours and animation assets: a world restored to name one reads it as 0 (an agent on its navmesh moves straight). The boot bundle cannot close.
#[og::returns(
    "Accepts a bundle close request; poll status and error for its outcome. Refused for an individual cooked asset, which stays with its bundle (a streamed one with its group)."
)]
pub fn release(
    /// The world that owns the asset.
    world: World,
    /// An uncooked asset handle or a runtime bundle handle.
    asset: Asset,
) -> Result<Void> {
}

/// A ready uncooked image's texture and size (og.load.imageData's, og.load.imagePixels').
#[og::returns(
    "Refused while it is pending (say so), when it failed (with its reason) or for another kind of asset."
)]
pub fn imageInfo(
    /// The world that owns the asset.
    world: World,
    /// A handle og.load.imageData (or og.load.imagePixels) answered.
    asset: Asset,
) -> Result<ImageInfo> {
}

/// The world's journal of host-timed loads, oldest first: uncooked loads put in place and runtime bundles opened, each with its tick. What a replay hands og.load.replayCompletions to finish each at the same tick. og replay --record keeps it in the trace.
pub fn completions(
    /// The world.
    world: World,
) -> List<LoadCompletion> {
}

/// Finish this world's host-timed loads at the ticks a recorded run did (its og.load.completions), not when this host finishes them: a load is held back until its tick, and at its tick the engine waits for it; a bundle the run opened at the call opens at the call. Call it before the first tick; og replay --compare does. A load the journal names as failed fails at its tick whatever this host made of it; one it never finished never finishes.
#[og::returns("Refused once a tick has run.")]
pub fn replayCompletions(
    /// The world.
    world: World,
    /// A recorded journal.
    completions: List<LoadCompletion>,
) -> Result<Void> {
}

/// A load completed.
#[og::event]
pub struct AssetReady {
    /// The handle.
    pub asset: Asset,
    /// The path it was loaded from.
    pub path: String,
}

/// A load failed.
#[og::event]
pub struct AssetFailed {
    /// The handle.
    pub asset: Asset,
    /// The path it was loaded from.
    pub path: String,
    /// Why, naming the fix.
    pub reason: String,
}
