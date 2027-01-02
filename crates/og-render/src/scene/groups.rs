//! RenderScene's frame data by group: plain data, no GPU types, so a
//! format crate can take each group whole.

use super::*;

/// The frame's look: its post effects and stylise, the custom post passes
/// and their parameters, and the colour filter.
#[derive(Debug)]
pub struct SceneLook {
    pub post: PostEffects,
    /// Stylisation after (and, for depth bands, with) the post stack: off
    /// by default ([`crate::Stylise`]).
    pub stylise: crate::Stylise,
    /// Custom post passes ([`RenderScene::add_post`], `post_custom.rs`) and
    /// their parameters, by handle.
    pub posts: Vec<crate::PostShader>,
    pub post_params: Vec<[[f32; 4]; crate::MAX_SHADER_PARAMS]>,
    /// The custom post passes the frame runs, in order (at most
    /// [`crate::MAX_CUSTOM_POSTS`]), after the built-in effects and before
    /// exposure, bloom and the tone curve (`PostEffects.custom` in the API).
    pub custom_post: Vec<crate::PostHandle>,
    /// The player's colour vision filter over the finished frame, scene and
    /// overlay alike (`None`: none; crate::ColorFilter).
    pub color_filter: Option<crate::ColorFilter>,
    /// The fog of war over the lit image (`post/sight.rs`; `None`: none).
    pub fog_of_war: Option<crate::FogOfWar>,
    /// How far over SDR white the presented frame may go (the UI's CSS
    /// `dynamic-range-limit`): the display pass ends it there and the tone
    /// curves roll off to it. Only an extended-range surface has room over
    /// SDR white.
    pub range_limit: og_draw::RangeLimit,
}

/// The overlay (its UI tree and canvases) and the UI's vector paths and
/// materials.
#[derive(Debug)]
pub struct SceneUi {
    /// Screen-space sprites and text over the finished frame (`None`: none).
    pub overlay: Option<Overlay>,
    /// og-ui's paint arena, drawn at the UI's layer of the overlay
    /// (`ui/paint.rs`); kept across frames, uploaded when its generation
    /// moves.
    pub paint: og_draw::paint::Paint,
    /// The glyph atlas the paint's [`og_draw::paint::PaintKind::Raster`]
    /// quads read: whoever paints fills it, the paint pass uploads the
    /// plots whose pixels changed.
    pub glyphs: og_draw::glyphs::SharedAtlas,
    /// Custom materials the paint's material groups draw with
    /// ([`RenderScene::add_ui_material`]).
    pub ui_materials: Vec<crate::ui::UiMaterialShader>,
}

/// The air and the weather: fog, fog volumes, clouds, aurora, the eye's
/// surface weather, the wind and what pushes the grass.
#[derive(Debug)]
pub struct SceneAtmosphere {
    /// The fog, a lit medium (`None`: none): drawn by the volume where
    /// [`crate::RenderQuality::volumetric_fog`] lets it (`volumetric.rs`),
    /// else in closed form (media.wgsl `media_between`).
    pub fog: Option<crate::Fog>,
    /// Fog inside regions (og.FogVolume), drawn in the volumetric medium
    /// with [`Self::fog`] (in its place where the scene has none).
    pub fog_volumes: Vec<crate::FogVolume>,
    /// Clouds in the procedural sky (`clouds.rs`; `None`: none). Drawn
    /// only with [`crate::Background::Procedural`].
    pub clouds: Option<crate::Clouds>,
    /// An aurora in the procedural sky (`aurora.rs`; `None`: none). Drawn
    /// only with [`crate::Background::Procedural`].
    pub aurora: Option<crate::Aurora>,
    /// Rain, puddles and snow on the lit surfaces (`None`: dry).
    pub surface_weather: Option<crate::SurfaceWeather>,
    /// The rain or snow that falls in a scene without
    /// [`Self::surface_weather`] (`None`: none falls): roofs keep it off, it
    /// splashes and it wets the lens there as everywhere, and the surfaces
    /// stay dry.
    pub falling: Option<crate::SurfaceWeather>,
    /// The rain and snow its weather may turn to (`None`: it has none).
    pub weather_ahead: Option<crate::WeatherAhead>,
    /// The wind that blows dust or sand along (m/s; `None`: none is in the
    /// air): walls and a roof together keep it out.
    pub blown: Option<Vec3>,
    /// Whether lightning may strike ([`crate::add_lightning`]): its bolt's
    /// pipelines are warmed before the first one.
    pub lightning: bool,
    /// The wind that sways the scattered copies (`None` or strength 0:
    /// still).
    pub wind: Option<crate::Wind>,
    /// How far the wind has carried its gusts and the fog's patches, in
    /// still air too.
    pub wind_drift: crate::WindDrift,
    /// The year the seasonal leaves live (og.Season; `None`: every leaf as
    /// modelled): each leaf of a species that follows it grows, turns and
    /// falls on its own day (`foliage::LeafCalendar`).
    pub leaves: Option<crate::foliage::LeafCalendar>,
    /// The way from the noon sun over the ground, x and z, a unit vector:
    /// moss keeps to the side of a stem that faces it.
    pub shade: glam::Vec2,
    /// The light in the rooms behind lit panes ([`crate::InstanceFx::lit`]):
    /// what a pane gives off, linear, as bright by any exposure of the meter.
    pub window_light: glam::Vec3,
    /// Local pushes on the simulated wind field (og.WindMotor,
    /// `wind_field.rs`): the nearest [`crate::wind_field::MAX_MOTORS`] drive it.
    pub wind_motors: Vec<crate::WindMotor>,
    /// What presses the grass and scattered copies (og.CoverPusher,
    /// `trample.rs`): the nearest [`crate::trample::MAX_PUSHERS`] press.
    pub grass_pushers: Vec<crate::GrassPusher>,
}

impl SceneAtmosphere {
    /// The air of the scene whose zero has gone to `origin`: what the
    /// renderer's own drops, mist and spray are blown by.
    pub fn air(&self, origin: Vec3) -> og_env::air::Air {
        let wind = self.wind.filter(|w| w.strength > 0.0);
        let drift = self.wind_drift.at - glam::DVec2::new(origin.x.into(), origin.z.into());
        og_env::air::Air {
            wind: wind.map_or(Vec3::ZERO, |w| w.direction * w.speed),
            gusts: wind.map_or(Default::default(), |w| w.gusts(drift)),
            motors: self.wind_motors.clone(),
            ..Default::default()
        }
    }
}

/// The 3D lighting: the sun and the local lights, their cookies, the baked
/// light and the irradiance field's regions, the reflection probes and the
/// environment.
#[derive(Debug)]
pub struct SceneLighting {
    pub light: DirectionalLight,
    /// Point and spot lights; the first [`MAX_LIGHTS`] are drawn.
    pub lights: Vec<LightDesc>,
    /// The least a point or spot light may add to a pixel, as the frame shows
    /// it, and be drawn there (area.wgsl `lamp_seen`); 0 draws them all.
    pub light_cutoff: f32,
    /// Light cookies of point and spot lights, by index into
    /// [`RenderScene::lights`] (`area.rs`).
    pub light_cookies: Vec<crate::LightCookie>,
    /// Baked lighting: lightmap pages, the lightmap uvs of the meshes drawn
    /// with them, the irradiance field's baked regions (`lightmap.rs`).
    /// Empty by default.
    pub baked: crate::BakedLighting,
    /// The irradiance field's live regions (field.rs): boxes of probes the
    /// probe GI traces while the game runs, over the baked region of the
    /// same box; the first [`crate::IRRADIANCE_REGIONS`]. Empty by default.
    pub live_regions: Vec<crate::IrradianceRegion>,
    /// Reflection probes: boxes reflecting a cube captured inside them
    /// instead of the environment (the first [`crate::MAX_REFLECTION_PROBES`]).
    pub reflection_probes: Vec<crate::ReflectionProbe>,
    pub environment: Environment,
    /// A cooked environment map lighting the scene instead of
    /// [`Environment::sky`] (three.js `scene.environment`), drawn as the
    /// background by [`Background::Sky`]; `None`: the sky lights it.
    pub environment_map: Option<crate::EnvironmentMap>,
}

/// The 3D world's ground and waters: water, terrains and their stamps,
/// scattered copies, grass, 3D fluids and the colliders they meet.
#[derive(Debug)]
pub struct SceneWorld {
    /// The bodies of water: seas, lakes and rivers (`systems/water`).
    pub water: Vec<crate::WaterBody>,
    /// Terrains drawn this frame (clipmaps of [`RenderScene::add_terrain`] data).
    pub terrains: Vec<crate::Terrain>,
    /// Meshes drawn as part of this frame's terrains (cliffs, arches,
    /// overhangs placed as terrain stamps): shaded with their terrain's
    /// layers and blended into its ground (`terrain.rs`).
    pub terrain_stamps: Vec<crate::TerrainStampDraw>,
    /// What has been pressed into the terrains' soft ground, oldest first.
    pub ground_marks: Vec<crate::GroundMark>,
    /// The wheels that roll over loose ground.
    pub raised: Vec<crate::Raised>,
    /// Copies scattered over this frame's terrains, placed and drawn by
    /// the renderer from cached chunks.
    pub scatters: Vec<crate::ScatterDraw>,
    /// The instance sets scatters draw copies from
    /// ([`crate::ScatterInstances::set`] names one).
    pub instance_sets:
        std::collections::BTreeMap<usize, std::sync::Arc<og_render_data::instances::InstanceSet>>,
    /// The species whose trees of the instance sets shed on the ground
    /// ([`crate::foliage::LeafSeason::species`]), in the order
    /// [`crate::Grass::fallen`] counts them. One is only ever added.
    pub sheds: Vec<u64>,
    /// What falls from each of [`Self::sheds`] now, in its order.
    pub leaf_falls: Vec<crate::foliage::LeafFall>,
    /// Boxes nothing grows in (og.CoverClearing): no scattered copy
    /// whose root stands in one, no blade of grass.
    pub scatter_clearings: Vec<crate::ScatterClearing>,
    /// Fields of grass over this frame's terrains, generated and drawn by
    /// the renderer on the GPU (`blades.rs`).
    pub grass: Vec<crate::GrassDraw>,
    /// 3D particle fluids, drawn as one screen-space surface after the
    /// opaque scene, the sky and water.
    pub fluids_3d: Vec<crate::Fluid3d>,
    /// The scene's solid shapes ([`crate::SceneCollider`]): what
    /// CPU-simulated particles with collision bounce off (the CPU path's
    /// stand-in for the depth buffer the compute path reads) and what
    /// visual bodies ([`crate::VisualBody`]) meet on the GPU. Empty by
    /// default.
    pub colliders: Vec<crate::SceneCollider>,
    /// The colliders that move, in their order ([`crate::ColliderMotion`]):
    /// what a visual fluid they meet is carried by. Empty by default.
    pub collider_motion: Vec<crate::ColliderMotion>,
    /// The world's og.ForceFields: what particles whose emitter takes a
    /// share of them ([`crate::ParticleEmitter::force_fields`]) are
    /// accelerated by, as bodies are. Empty by default.
    pub force_fields: og_env::force::Forces,
}

/// The effects drawn among the scene: particles and their history, trails,
/// ribbons and beams, effect meshes, lines and points (each with its
/// layers), and the decals with their atlas.
#[derive(Debug)]
pub struct SceneEffects {
    /// Running particle systems (state is kept by their id).
    pub particles: Vec<ParticleSystem>,
    /// System id to this frame's skinned instance for visual mesh births.
    pub particle_surfaces: og_core::IdMap<u64, usize>,
    /// Each running system's ticks by its id, as each tick ended
    /// ([`crate::ParticleHistory`]): the ticks a system has not been drawn
    /// at step as they were. A system absent here steps by the frame's
    /// system alone.
    pub particle_history: og_core::IdMap<u64, std::sync::Arc<crate::ParticleHistory>>,
    /// Systems the host simulated itself (its tick ran
    /// [`crate::CpuParticles::advance`] to read their events), by
    /// [`ParticleSystem::id`]: the renderer draws these particles and their
    /// sub-emitters' as they are instead of simulating them, so what is
    /// drawn is what the game read. A system absent here simulates as usual.
    pub hosted_particles: Vec<(u64, std::sync::Arc<crate::CpuParticles>)>,
    /// The same for `particles` (billboards and 2D sprite particles alike).
    pub particle_layers: Vec<u32>,
    /// A preloaded scene or a system can spawn a trail. Compile its history
    /// kernel in idle time without allocating history or drawing a trail.
    pub prepare_trails: bool,
    pub trails: Vec<Trail>,
    /// Trails drawn in the sprite order at a layer (2D) instead of with the
    /// 3D scene: `(Trail::id, layer)`.
    pub trail_layers: Vec<(u64, i32)>,
    pub ribbons: Vec<Ribbon>,
    pub beams: Vec<Beam>,
    /// Meshes drawn with an effect material this frame (`effect.rs`).
    pub effect_meshes: Vec<crate::EffectMesh>,
    /// Line sets drawn this frame (`lines.rs`): in the scene or over the
    /// finished frame (debug draw, screen lines).
    pub lines: Vec<crate::Lines>,
    /// The same for `lines` and `points` (scene sets; overlay and screen
    /// sets draw on the main frame whatever their masks).
    pub line_layers: Vec<u32>,
    /// Point clouds drawn this frame (`points.rs`).
    pub points: Vec<crate::Points>,
    pub point_layers: Vec<u32>,
    /// Projected decals (the first [`crate::MAX_DECALS`] are drawn).
    pub decals: Vec<Decal>,
}

/// The 2D scene: sprites and texts with their order, outlines, shadows,
/// shading, layers, light masks and facing, tile layers, sprite arrays,
/// sprite effects and meshes, the 2D lighting, lights and occluders, 2D
/// water and metaballs.
#[derive(Debug)]
pub struct SceneSprites {
    /// The side of a logical pixel in world units when what the scene draws in 2D
    /// moves by whole ones, else 0. Its sprites come snapped; the renderer snaps
    /// the sprite-mode particles it simulates.
    pub grid: f32,
    /// 2D quads drawn after the 3D scene, blended, sorted by layer.
    pub sprites: Vec<Sprite>,
    /// MSDF text, sorted with the sprites by layer.
    pub texts: Vec<Text>,
    /// Sort keys of single sprites within their layer (top-down y sorting):
    /// a layer draws its sprites by ascending key, then texture, then
    /// submission order; a sprite without one has key 0.
    pub sprite_order: Vec<SpriteOrder>,
    /// Outlines of single world texts, by text index.
    pub text_outlines: Vec<TextOutline>,
    /// Tile layers: chunked quads drawn through the sprite batch, each
    /// under the sprites of its layer.
    pub tile_layers: Vec<TileLayer>,
    /// Sprites drawn from a layer of a texture array instead of their
    /// texture, by sprite index (world sprites only; the last entry for an
    /// index wins). Sprites of one array draw as one run whatever their
    /// layers, so a sheet of frames in an array batches across frames.
    pub sprite_arrays: Vec<SpriteArray>,
    /// Drop shadows of single world sprites, by sprite index (the last
    /// entry for an index wins): each a flattened dark copy of the sprite
    /// on the ground plane y = 0 cast along [`RenderScene::light`], drawn
    /// before every sprite of its layer.
    pub sprite_shadows: Vec<SpriteShadow>,
    /// Pixel outlines of single world sprites, by sprite index (the last
    /// entry for an index wins; [`SpriteOutline`]).
    pub sprite_outlines: Vec<SpriteOutline>,
    /// Material shaders of single world sprites, by sprite index (the last
    /// entry for an index wins; [`SpriteShading`]).
    pub sprite_shading: Vec<SpriteShading>,
    /// The same for the world `sprites` (with their drop shadows, glow and
    /// afterimages drawn from them).
    pub sprite_layers: Vec<u32>,
    /// Each world sprite's 2D light layers (`og.LightMask2D`), by index in
    /// `sprites`: lit by the [`crate::Light2d`]s whose `layers` share a
    /// bit with it. An index past the end is 1 (layer 0, every light's
    /// default). A frame lights at most [`crate::MAX_LIGHT_MASKS_2D`]
    /// different masks apart; a further one is lit as mask 1.
    pub sprite_light_masks: Vec<u32>,
    /// How each world sprite faces the camera, by index in `sprites`
    /// (billboards): an index past the end is [`SpriteFacing::None`], the
    /// xy plane. A faced sprite without a [`RenderScene::sprite_order`] key
    /// (and tone mapped) draws among the transparent meshes, back to front
    /// with them by the view depth of its anchor from the eye that draws
    /// it, its drop shadow before them; with a key it keeps the sprites'
    /// (layer, key) order. Culled by its bounds (a sphere round the anchor
    /// through the farthest corner) against that camera's frustum. Its
    /// drop shadow is cast by the quad stood upright facing the sun, so it
    /// shows the sprite's whole shape from every camera.
    pub sprite_facing: Vec<SpriteFacing>,
    /// World texts turned to the camera ([`TextFacing`], by text index; the
    /// last entry for an index wins; a text without one stays in the xy
    /// plane), as [`RenderScene::sprite_facing`] turns sprites.
    pub text_facing: Vec<TextFacing>,
    /// Effects on single sprites (flash, glow, blend), by sprite index.
    pub sprite_fx: Vec<SpriteFx>,
    /// Textured triangles drawn in the sprite order (a 2D skeleton's
    /// attachments): [`crate::SpriteMesh`].
    pub sprite_meshes: Vec<crate::SpriteMesh>,
    /// 2D lighting of the sprite layers (`None`: sprites are unlit).
    pub lighting_2d: Option<Lighting2d>,
    pub lights_2d: Vec<Light2d>,
    pub occluders_2d: Vec<Occluder2d>,
    /// Side-on 2D water bodies, drawn in the sprite order.
    pub water_2d: Vec<crate::Water2d>,
    /// 2D fluids drawn as metaballs in the sprite order (the first
    /// [`crate::MAX_FLUIDS`]; fluids of one group are one surface).
    pub metaballs: Vec<crate::Metaballs>,
}

/// A producer's promise about a frame's [`SceneObjects::instances`]
/// against a list it numbered before: the renderer skips comparing what it
/// promises with the list it last read, so a broken promise draws a stale
/// frame. The default promises nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeptInstances {
    /// This list's number (0: unnumbered).
    pub list: u64,
    /// The list whose first `count` instances these are, bit for bit, at
    /// the same places (0: none).
    pub from: u64,
    pub count: usize,
    /// Whether those `count` instances' previous transforms (when there is
    /// one per instance) are their transforms, bit for bit — except any
    /// indices listed in [`SceneObjects::dirty_instances`].
    pub still: bool,
}

/// The 3D objects: mesh instances (layers, levels, previous transforms),
/// skinned instances with their palettes, morphs and baked clips, crowds,
/// deformed vertices, impostors, debris, and how meshes are drawn (meshlets,
/// LOD bias and debug, visibility buffer, cloth subdivisions).
#[derive(Debug)]
pub struct SceneObjects {
    /// Objects to draw this frame, in any order.
    pub instances: Vec<Instance>,
    /// Stable (entity, part) names in submission order, when supplied. The
    /// two levels of a fading part share its name. The parts of an entity's
    /// model stand together, and come into a display's picture together.
    pub instance_keys: Vec<(u64, u32)>,
    /// (mesh, material) pairs that instances drawn on a later frame will
    /// draw with: a model decoded now, before any entity draws it. The
    /// frame starts their pipelines (lit, prepass and shadow, whole and
    /// fading in) on the compile workers without drawing them, so the
    /// frame that first draws one waits for none. The host keeps them
    /// listed until a frame's stats say none of them is still being made
    /// ([`crate::FrameStats::compiling_ahead`]), then clears it.
    pub prepare: Vec<(MeshHandle, MaterialHandle)>,
    /// Keep the lighting branches of preloaded scenes in the shared shader
    /// for this scene store's lifetime. Only actual lights illuminate a frame.
    pub prepare_local_lights: bool,
    pub prepare_area_lights: bool,
    /// A loaded model or effect can throw debris: its kernels compile in
    /// idle time, before the first piece.
    pub prepare_debris: bool,
    /// Three.js layer masks of the instances, by index in `instances`
    /// (bit `n` set: on layer `n`): an index past the end is on layer 0
    /// alone (mask 1), as every object is in three.js. A camera draws the
    /// instances whose mask shares a bit with its own
    /// ([`RenderScene::camera_layers`], [`crate::View::layers`]); the shadow
    /// maps take every caster whatever its layers, so a body hidden from a
    /// first-person camera still casts its shadow.
    pub instance_layers: Vec<u32>,
    /// The level each clustered instance draws on the meshlet path, by
    /// instance index (same order as `instances`), when its caller picked
    /// it: og-runtime picks one level per model by its largest error and
    /// keeps it near a boundary (`lod.rs` [`crate::lod::select`] with
    /// hysteresis), so the meshlet path draws what the regular path draws
    /// for its parts. Every view and shadow pass draws that level (a
    /// level past the mesh's coarsest draws the coarsest); `u8::MAX`, or
    /// an instance past the end, leaves it to the renderer, which picks
    /// each instance's level by its own screen-space error per view.
    pub instance_levels: Vec<u8>,
    /// What lies on the things that carry it themselves, named by their
    /// instances, rigid and skinned ([`crate::InstanceFx::worn`]). With any,
    /// the frame draws the weather on surfaces under a dry sky too.
    pub worn: Vec<crate::Worn>,
    /// Each instance's transform in the previous frame (same order as
    /// `instances`), for per-object motion blur. Ignored unless its length
    /// equals `instances`'; then only the camera's motion blurs.
    pub previous_transforms: Vec<Mat4>,
    /// What the producer of `instances` promises of them against a list it
    /// made before, so the renderer need not compare them again
    /// ([`KeptInstances`]); the default promises nothing.
    pub kept: KeptInstances,
    /// Sorted, deduplicated indices strictly below `kept.count` whose
    /// `Instance` changed since `kept.from` (empty when `kept.from == 0` or
    /// everything in `0..kept.count` is unchanged).
    pub dirty_instances: Vec<u32>,
    /// Number of leading instances (`0..static_count`) emitted as static.
    /// Bins split on `i < static_count` so dynamic props do not share a
    /// shadow batch with static geometry. `0` leaves all instances unsplit.
    pub static_count: usize,
    pub skinned_instances: Vec<SkinnedInstance>,
    /// `instance_keys` for `skinned_instances`: a model's rigid and skinned
    /// parts share its entity.
    pub skinned_keys: Vec<(u64, u32)>,
    /// `instance_layers` for `skinned_instances`.
    pub skinned_layers: Vec<u32>,
    /// This frame's joint palettes ([`SkinnedInstance::palette`] indexes them).
    pub joint_palettes: Vec<JointPalette>,
    /// Each joint palette's joints as the previous frame drew them, in
    /// the world (the transform its instances were drawn at times each
    /// joint), same order as `joint_palettes`: TAA's motion vectors of
    /// skinned meshes. Ignored unless its length equals
    /// `joint_palettes`'; a palette whose joint count differs, or a mesh
    /// with morph targets alone, moves with the camera only.
    pub previous_joint_palettes: Vec<JointPalette>,
    /// Each skinned instance's blendshape weights as the previous frame drew
    /// them, same order as `skinned_instances`: TAA's motion vectors of a
    /// morphing mesh (the palette buffer's previous section, `skin.rs`).
    /// Ignored unless its length equals `skinned_instances`'; then the
    /// morph moves with the camera only.
    pub previous_morph_weights: Vec<[f32; crate::MAX_MORPH_TARGETS]>,
    /// Animation clips baked into joint palettes, played on the GPU by
    /// skinned instances with [`crate::SkinnedInstance::baked`] (crowds):
    /// kept from frame to frame; a frame uploads only the clips its
    /// instances use (`skin.rs`, the palette buffer's layout).
    pub baked_clips: Vec<crate::BakedClip>,
    /// Crowds: thousands of copies of one skinned model, each posed by a
    /// baked clip, culled, given a level and drawn on the GPU-driven path
    /// (`crowd.rs`).
    pub crowds: Vec<crate::Crowd>,
    /// The vertices of skinned instances that bring their own
    /// ([`crate::SkinnedInstance::deformed`] indexes it): a simulated
    /// garment's points, in each instance's space.
    pub deformed_vertices: Vec<crate::DeformedVertices>,
    /// Each `deformed_vertices` entry as the previous frame drew it, same
    /// order, in this frame's instance space: TAA's motion vectors of a
    /// swinging garment (the palette buffer's previous section, `skin.rs`).
    /// An entry whose count differs, or a list whose length differs, moves
    /// with the camera and the instance only.
    pub previous_deformed_vertices: Vec<crate::DeformedVertices>,
    /// Models drawn as their impostors this frame (`impostor.rs`): each a
    /// camera-facing card, drawn with the scattered copies' passes.
    pub impostors: Vec<crate::ImpostorDraw>,
    /// Whether instances of clustered meshes draw through the meshlet path
    /// (`meshlet.rs`): their level picked and their clusters culled on the
    /// GPU. True by default; false draws them as any mesh, level 0.
    pub meshlets: bool,
    /// The scene's level-of-detail bias for clustered meshes and scattered
    /// copies (`lod.rs`'s bias: 2 keeps detail twice as far, 0 the full
    /// mesh), 1 by default.
    pub lod_bias: f32,
    /// Whether the meshlet path rasterises the camera's small clusters of
    /// opaque materials in compute into a visibility buffer and shades
    /// them in one resolve per batch (`meshlet.rs`); true by default.
    /// False draws every cluster by the hardware.
    pub visibility_buffer: bool,
    /// Draw segments per coarse cloth/soft-body edge; zero selects two, 1–8.
    pub cloth_subdivisions: u32,
    /// Fine pieces of broken props, simulated and drawn on the GPU only
    /// ([`crate::DebrisPiece`], `debris.rs`): each drawn by instances of
    /// [`RenderScene::instances`] whose transforms the GPU writes. They
    /// collide with [`RenderScene::colliders`]. Empty by default.
    pub debris: Vec<crate::DebrisPiece>,
}

/// How a video or camera plate fits the viewport (`cover` crops to fill; `contain` letterboxes cleanly).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlateFit {
    #[default]
    Cover,
    Contain,
}

/// A full-screen video or camera plate composited inside the main render pass
/// (under the scene at the far plane, or over the scene before Tonemap and Stylise).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FramePlate {
    /// Current picture (`None` when dissolving out of `previous` into the live scene).
    pub texture: Option<TextureHandle>,
    /// Previous picture dissolving out underneath (`None` without a dissolve).
    pub previous: Option<TextureHandle>,
    /// Dissolve progress `0..=1`: `0` shows `previous`, `1` shows `texture`.
    pub mix: f32,
    /// Viewport aspect fit (`Cover` or `Contain`).
    pub fit: PlateFit,
    /// Whether the picture carries alpha to composite over the scene (keyed footage).
    pub alpha: bool,
}

impl Default for FramePlate {
    fn default() -> Self {
        Self {
            texture: None,
            previous: None,
            mix: 1.0,
            fit: PlateFit::Cover,
            alpha: false,
        }
    }
}

impl FramePlate {
    /// Single opaque texture with `Cover` fit (the classic `Camera.backgroundTexture`).
    pub fn single(texture: TextureHandle, fit: PlateFit) -> Self {
        Self {
            texture: Some(texture),
            previous: None,
            mix: 1.0,
            fit,
            alpha: false,
        }
    }

    /// Whether this plate draws anything this frame.
    pub fn active(&self) -> bool {
        (self.texture.is_some() && self.mix > 0.0) || (self.previous.is_some() && self.mix < 1.0)
    }

    /// Whether an over-scene plate completely covers the viewport with opaque
    /// video/letterbox bars, hiding any 3D geometry behind it.
    pub fn is_opaque_cover(&self) -> bool {
        if self.alpha {
            return false;
        }
        match (self.texture.is_some(), self.previous.is_some()) {
            (true, true) => true,
            (true, false) => self.mix >= 0.999,
            (false, true) => self.mix <= 0.001,
            (false, false) => false,
        }
    }
}

/// The frame's clock and view: its tick and rate, interpolation, the camera
/// (its cut and layers), the viewport views, the world origin, the debug
/// view, the quality, the camera shake and the CSS height.
#[derive(Debug)]
pub struct SceneFrame {
    /// The game's tick (drives beams' scroll and film grain; particle
    /// systems and trails carry their own).
    pub tick: u64,
    /// Ticks per second (the fixed step of particles and trails).
    pub tick_rate: f32,
    /// A display frame drawn between the last two ticks (render
    /// interpolation): its alpha, 0 at the tick before `tick` and 1 at
    /// `tick`, as the blended transforms are drawn; `None` draws `tick`.
    /// The sea's clock runs at it, so waves move at the display's rate and
    /// stay in step with the floaters drawn on them.
    pub interpolation: Option<f32>,
    /// Elapsed wall-clock seconds since the previous rendered frame (`0.0`
    /// when unknown or in headless tick-stepped captures). Temporal passes
    /// (auto-exposure, FSR 3.1) use this instead of integer tick deltas so
    /// 120–240 Hz display frames advance smoothly without stalling or
    /// over-decaying history.
    pub frame_dt_s: f32,
    pub camera: Camera,
    /// The camera cut into this frame (a teleport or a cut between shots):
    /// motion blur takes no camera motion from the frame before, and TAA
    /// starts from this frame's samples ([`crate::Renderer::reset_history`]).
    pub camera_cut: bool,
    /// The display still shows the picture before a camera cut, and this frame
    /// is drawn out of its sight: its uploads, pipelines, probes and exposure
    /// are ready in the first one shown.
    pub unseen: bool,
    /// The scene is still arriving (models fading in, textures and
    /// pipelines on their way): auto exposure meters this frame at once
    /// instead of adapting from one that drew less of it, so the first
    /// whole frame starts from its own light, as a capture does.
    pub loading: bool,
    /// The loading screen covers the frame, this much of 1 ready: a host shows
    /// the UI alone ([`crate::Renderer::render_cover`]) and draws the scene out
    /// of sight until it is whole.
    pub cover: Option<f32>,
    /// More of what it waits for under that screen comes in as frames are
    /// drawn: models, textures, ground.
    pub arriving: bool,
    /// All of it is there, and the screen only stays for the player's press.
    pub waiting: bool,
    /// The game waits for its loading, or og.render.compile has pipelines
    /// left to make, on a host that compiles few at once: a frame asks for
    /// none ahead of its use, which would take their turn.
    pub awaited: bool,
    /// og.GlobalIllumination's probes do not start yet: the ground they
    /// trace is being made ([`RenderScene::trace_terrain`]).
    pub probes_wait: bool,
    /// The view the motion blur moves from, where the last frame drawn is not it.
    /// Kept separate from TAA's displayed-frame projection history.
    pub motion_camera: Option<Camera>,
    /// The main camera's layer mask (three.js `Camera.layers`): it draws
    /// the instances, skinned instances, world sprites, scene lines and
    /// points and particle systems whose masks share a bit with it, as each
    /// [`crate::View`] does with its own. 1 by default; 0 draws none of
    /// them. What carries no mask (the sky, terrain, scattered copies,
    /// water, trails, text, tile layers and sprite meshes) draws on every
    /// camera.
    pub camera_layers: u32,
    /// Main shot and outgoing shot: eye-relative pivot xyz and blend weight;
    /// last row holds their cutaway radii and the main-view flag.
    pub sightlines: [[f32; 4]; 3],
    /// A plate behind the scene in the background's place
    /// (og.Camera.backgroundTexture or a flow's `layer under` footage), drawn
    /// at the far plane as display-referred (`HDR.a = 0`, outside exposure and
    /// the tone curve, while still receiving bloom, grading and Stylise).
    /// Supports dual-slot dissolves (`texture` over `previous` at `mix`) and
    /// `cover` / `contain` aspect fitting. Replaces the drawn sky only.
    pub plate: Option<FramePlate>,
    /// A plate drawn over the scene after sprites and before Tonemap and
    /// Stylise (a flow's `layer over` footage, fullscreen interactive film,
    /// keyed alpha video, or a dissolve between video and a live scene).
    pub plate_over: Option<FramePlate>,
    /// Secondary cameras drawn into render targets or viewports of the
    /// frame, before it in [`crate::View::order`] (`views.rs`).
    pub views: Vec<crate::View>,
    /// Where the zero of the scene's coordinates is in the caller's world
    /// ([`RenderScene::rebase`], `origin.rs`): the frame is drawn relative
    /// to it, and the shaders that read world position for its look add
    /// it back. Zero by default.
    pub origin: Vec3,
    pub debug: DebugView,
    /// What the frame may cost: switches and sizes over what the rest of
    /// the scene asks for (`quality.rs`). The default draws all of it.
    pub quality: crate::RenderQuality,
    /// Screen shake applied to the camera.
    pub shake: CameraShake,
    /// The output's height in CSS pixels, which line widths and point sizes
    /// are measured in (0: one CSS pixel per device pixel).
    pub css_height: f32,
    /// A capture drawn as a reference ([`crate::Renderer::capture_frame`]): a
    /// pure function of the scene, its frame history started afresh and
    /// converged ([`crate::Renderer::render_capture`]). Otherwise a capture
    /// is drawn as the next frame after the display's, with its history.
    /// False by default; display frames never read it.
    pub reference: bool,
    /// A frame for the display: it draws without a pipeline that is not
    /// ready yet (a draw skipped, work kept by later frames left for one;
    /// gpu/deferred.rs), where any other frame waits for every pipeline it
    /// meets. False by default; a capture always waits.
    pub display: bool,
    /// Warm the scripted frame's shaders without blocking a display draw.
    pub prepare_scripted: bool,
}

impl SceneFrame {
    /// Fraction between the previous and current fixed states on the display clock.
    pub(crate) fn tick_fraction(&self) -> f32 {
        if self.tick == 0 {
            1.0
        } else {
            self.interpolation.unwrap_or(1.0).clamp(0.0, 1.0)
        }
    }

    /// Continuous render clock in seconds: interpolates smoothly between
    /// `tick - 1` and `tick` when `interpolation` is `Some(alpha)`, so wind,
    /// clouds, aurora, water, and shader animations run at display refresh.
    pub fn render_time_s(&self) -> f64 {
        let rate = if self.tick_rate > 0.0 {
            f64::from(self.tick_rate)
        } else {
            60.0
        };
        let ticks = match self.interpolation {
            Some(_) if self.tick > 0 => self.tick as f64 - 1.0 + f64::from(self.tick_fraction()),
            _ => self.tick as f64,
        };
        ticks / rate
    }
}
