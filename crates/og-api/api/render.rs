//! What is drawn: meshes with materials. Draws are instanced by (geometry, material) automatically; there is no per-object draw call.
#![og::module(
    render,
    core(
        Mesh,
        DirectionalLight,
        SpotLight,
        RenderSettings,
        PostEffects,
        Lighting2D,
        Light2D,
        Occluder2D,
        LightMask2D,
        Decal,
        ParticleSystem,
        Sprite,
        boxGeometry,
        planeGeometry,
        sphereGeometry,
        standardMaterial,
        cylinderGeometry,
        RenderOptions,
        StandardMaterialDesc,
        BoxGeometryDesc,
        PlaneGeometryDesc,
        SphereGeometryDesc,
        CylinderGeometryDesc
    )
)]

/// Vertex and index data, as three.js BufferGeometry. Comes from a loaded glTF.
#[og::handle]
pub struct Geometry;

/// A material instance.
#[og::handle]
pub struct Material;

/// A cooked texture.
#[og::handle]
pub struct Texture;

/// A Geometry handle field.
#[og::column(array = Uint32Array, stride = 2, value = Geometry)]
pub struct Geometry;

/// A Material handle field.
#[og::column(array = Uint32Array, stride = 2, value = Material)]
pub struct Material;

/// Which faces are drawn, as three.js FrontSide, BackSide and DoubleSide.
pub enum Side {
    /// Front faces only.
    front,
    /// Back faces only.
    back,
    /// Both.
    double,
}

/// The backend the renderer runs on: RenderCapabilities.backend, and the probe's hello reports it as its tier. Reference frames are filed under it.
pub enum RenderBackend {
    /// WebGPU in a browser.
    webgpu,
    /// Native Vulkan on a GPU.
    vulkan,
    /// Native Vulkan on a CPU rasterizer (Mesa lavapipe or llvmpipe, SwiftShader): the executors' sandboxes. Frame times there say nothing about a player's GPU.
    #[og::name("vulkan-cpu")]
    VulkanCpu,
    /// Native Metal.
    metal,
    /// Native Direct3D 12.
    dx12,
    /// No renderer (a sandbox without a GPU; natively also OG_RENDERER=none): the simulation, the dumps and the world hash are the same as with one, a screenshot step writes no PNG and reports its frame unchecked, and capture answers null.
    none,
}

/// The feature set the renderer was made for, as og-render's Tier: it caps what the device may use (RenderCapabilities.caps), and a pass whose needs it lacks draws its fallback or not at all. Chosen by the host, never by the backend.
pub enum RenderTier {
    /// Whatever the device can do (WebGPU, Vulkan, Metal, DX12). Also without a renderer.
    full,
    /// The mini-game WebGPU set: no multiple render targets, asynchronous pipelines or timestamps.
    miniGame,
    /// The GL tier: as miniGame, and no compute, nor the storage and indirect execution WebGL2 lacks with it.
    gl,
    /// WebGPU's compatibility mode (GLES and D3D11 devices): no vertex-stage storage, per-target blending or rg32 storage; 4096-texel textures, 128-invocation workgroups, no MSAA (msaa4 resolves to fxaa) and no order-independent transparency (blended surfaces sorted back to front).
    compat,
}

/// What the device can do under RenderCapabilities.tier, as og-render's Caps: every decision the renderer makes about the device reads this set. All false without a renderer.
pub struct RenderCaps {
    /// Compute passes.
    pub compute: bool,
    /// More than one colour attachment in a render pass.
    pub mrt: bool,
    /// Pipelines compiled off the frame: on worker threads natively, asked for asynchronously on the web.
    pub asyncPipelines: bool,
    /// Timestamp queries granted by the device (gpuTimestamps also needs a build that keeps them).
    pub timestamps: bool,
    /// Indirect draws and dispatches.
    pub indirect: bool,
    /// Indirect draws with a first instance.
    pub indirectFirstInstance: bool,
    /// Storage written from fragment shaders.
    pub fragmentStorage: bool,
    /// Storage read in the vertex stage.
    pub vertexStorage: bool,
    /// Colour targets of one pipeline blended each their own way: order-independent transparency's targets and the 2D lights' directions need it.
    pub independentBlend: bool,
    /// Storage bindings of two-channel 32-bit textures: scattered impostor cards take the depth prepass's surface with it, and search their frames again without it.
    pub rg32Storage: bool,
    /// Render-attachment support for rg32float textures (2D shadow maps and dual-channel float targets); falls back to rgba16float without it.
    pub rg32Renderable: bool,
    /// Extended per-stage binding budgets (at least 24 sampled textures and 8 storage buffers per stage) beyond WebGPU compatibility limits.
    pub highBindingSlots: bool,
    /// Render-attachment support for packed 32-bit HDR RGB (rg11b10ufloat) post-processing targets.
    pub rg11b10Renderable: bool,
    /// Unclipped depth (depth-clip-control), preventing near-plane shadow pancaking clips on directional shadow cascades.
    pub depthClipControl: bool,
    /// Native 16-bit floating-point WGSL arithmetic (shader-f16) for half-precision post-processing passes.
    pub shaderF16: bool,
    /// Subgroup / warp wave intrinsics (subgroups) for 256-lane prefix scans and reductions.
    pub subgroup: bool,
    /// Hardware multi-draw indirect coalescing across contiguous compatible draw batches.
    pub multiDrawIndirectCount: bool,
    /// Native bindless sampled texture arrays with non-uniform indexing (1024-slot shared material table).
    pub bindlessTextures: bool,
}

/// Antialiasing, as og-render's Antialias. RenderCapabilities.antialias reports what the device resolved.
pub enum Antialias {
    /// The engine's default method, on every backend (WebGPU, Metal, Vulkan, DX12): 4x MSAA in a 2D project (project.ts's create.form is 2d), where TAA's jitter and history blend would soften nearest-sampled pixel art; TAA in a 3D one.
    tier,
    /// One sample per pixel.
    off,
    /// 4x MSAA (what tier resolves to in a 2D project): sharp sprites and text, no temporal blur; FXAA where the HDR format cannot be multisampled.
    msaa4,
    /// Temporal antialiasing (what tier resolves to in a 3D project): a sub-pixel jitter per frame and a reprojected history; converges over about eight frames. The history is resampled with a Catmull-Rom filter, which keeps it sharp under motion; RenderOptions.taaSharpen sharpens after it.
    taa,
    /// FXAA: one full-screen pass over the tonemapped image (the overlay stays sharp), no extra samples and nothing to converge; softer than MSAA on fine texture.
    fxaa,
    /// SMAA 1x high preset: perceptual luma edges, area/search weights and neighbourhood blending over the tonemapped image; the overlay stays sharp. No jitter or history; an alternative to TAA, not combined with TAAU.
    smaa,
    /// SMAA temporal 2x: two quarter-pixel-jittered SMAA frames, reprojected with the engine's camera and object velocity and neighbourhood rejection. Exclusive of MSAA, and taaSharpen does not apply. Below render scale 1 two frames reconstruct nothing the scene was not drawn at, so the frame then resolves as under taa, with RenderSettings.upscaler.
    smaaT2x,
}

/// How lit surfaces filter their lights' shadows (RenderSettings.shadowFilter), as og-render's ShadowFilter.
pub enum ShadowFilter {
    /// One bilinear comparison: a hard edge a texel wide. The low preset.
    hard,
    /// A 3x3 tent (four comparisons): the same soft edge at any distance from the caster. The medium preset and the default.
    soft,
    /// Contact hardening: sharp where a caster touches its receiver, spreading with the distance between them by the light's size (DirectionalLight.angularRadius, PointLight.radius, a RectAreaLight's extent). The high preset; drawn as soft on the compatibility, mini-game and WebGL2 tiers.
    layered,
}

/// A ShadowFilter field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ShadowFilter)]
pub struct ShadowFilter;

/// What the play surface presents, as og-render's DisplayOutput (RenderOptions.output). Offscreen and headless renderers, and so every capture and reference frame, are sRGB at standard range whatever it says.
pub enum DisplayOutput {
    /// The widest the surface and display offer: extended range (HDR) with the Display P3 gamut, else Display P3 at standard range, else sRGB. A display that reports no headroom (an SDR monitor on a Mac) takes Display P3 at standard range.
    best,
    /// Display P3 at standard range where the surface offers it, never extended range.
    wide,
    /// sRGB at standard range on every surface, the output before wide gamut and HDR.
    srgb,
}

/// The temporal resolve under TAA (RenderSettings.upscaler), as og-render's Upscaler: what turns the jittered frame, drawn at the render scale, into the output. RenderCapabilities.upscalers names the ones this device draws. Without TAA or SMAA T2x neither runs: the frame is scaled bilinearly.
pub enum Upscaler {
    /// The engine's TAA resolve with temporal upscaling: one pass, a neighbourhood clamp of the history and its Catmull-Rom resampling, then the tonemap's sharpening at RenderOptions.taaSharpen.
    taau,
    /// AMD FidelityFX Super Resolution 3.1's upscaler (MIT), in fp32 without subgroups so it runs alike on every host: depth-based disocclusion, thin-geometry locks, luma instability, Lanczos upsampling, then the tonemap's sharpening at taaSharpen's strength; transparent surfaces feed its reactive mask.
    fsr3,
    /// fsr3 while the scene is drawn smaller than the output (render scale below 1, automatic quality's included), where it keeps the thin and moving detail taau loses; taau at the output's size, which costs less. A device without fsr3 (RenderCapabilities.upscalers) draws taau.
    auto,
}

/// An Upscaler field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = Upscaler)]
pub struct Upscaler;

/// What the debug overlay shows besides og.debug's draws (og.debug.setView, RenderOptions.debugView, `debug:<view>`, and by the same names all but physics, nav and bounds as a `screenshot` step's `pass=`), drawn over the finished frame; the lit image's views (cascades, ao, albedo, iblDiffuse, iblSpecular, direct, aoDepth, aoRaw, normals, clay) draw in place of the lit image instead, for looking at one term of the lighting. Streams add views as they add what to show.
pub enum DebugView {
    /// Only og.debug's draws.
    none,
    /// The colliders' shapes, joints and contacts as the last physics step left them.
    physics,
    /// The navigation grids (blocked cells) and navmeshes (polygon edges), and every og.NavAgent's path.
    nav,
    /// Every drawn mesh's bounds (its geometry's box at its transform).
    bounds,
    /// Every og.Model tinted by the level of detail it draws (green the full mesh, yellow level 1, orange level 2, red level 3 and beyond), so the levels' distances read in one frame.
    lod,
    /// In place of the lit image: each lit pixel coloured by the directional light's shadow cascade that covers it (red, green, blue, yellow for cascades 0 to 3; black beyond the last).
    cascades,
    /// In place of the lit image: the screen-space ambient occlusion term (white unoccluded), with PostEffects.ao set.
    ao,
    /// In place of the lit image: the lit materials' base colour after their maps and hooks, unlit.
    albedo,
    /// In place of the lit image: the diffuse image-based light (Environment's map or sky) each lit material receives.
    iblDiffuse,
    /// In place of the lit image: the specular image-based light each lit material reflects.
    iblSpecular,
    /// In place of the lit image: the direct light (directional, point and spot lights, shadows applied) each lit material receives.
    direct,
    /// The ao view with the depth the ambient occlusion pass reads in place of its term, as its fraction of a metre (one ramp per metre), to check the depth the AO sees.
    aoDepth,
    /// The ao view before the term's depth-aware blur, to tell the search's noise from the blur's.
    aoRaw,
    /// The dominant terrain layer's projection weights, X, Y and Z as RGB (green: read from above; a biplanar layer shows at most two). Dark lines show clipmap cells and white marks the outer morph band. dump_entity reports the clipmap regions and their triangle spacing.
    terrain,
    /// Terrain's strongest raw layer (control times slope and altitude), coloured by index; magenta means the first-layer fallback. Brightness shows its share before height blending.
    terrainLayers,
    /// Terrain normal-map mip footprint: one colour per estimated isotropic mip, darkening between levels. This is a derivative-based estimate, not the hardware anisotropic mip selection.
    terrainMip,
    /// Dominant raw terrain layer's projection weights, X, Y and Z as RGB (green: read from above; a biplanar layer shows at most two), without cell or morph overlays.
    terrainProjection,
    /// Dominant raw terrain layer's vertical albedo texel footprints for X/Y/Z projections as RGB, each linear channel d/(1+d) for d base-level texels per vertical screen pixel (0.5: one texel per pixel), measured before projection weighting; a missing albedo shows the unsupported checker.
    terrainDensity,
    /// In place of the lit image: the world-space normal the lights read, after normal maps, as N * 0.5 + 0.5.
    normals,
    /// In place of the lit image: the light on one pale matte material instead of each surface's own, showing form and lighting without colour, maps or gloss.
    clay,
}

/// How the main camera's blended surfaces (transparent materials, alpha billboards, alpha particles and trails) are composited, as og-render's Transparency: in any order, never sorted. Additive effects stay additive and drawn after them; 2D sprites, text and the UI keep their layer order; secondary cameras, reflections and probe faces still sort back to front. RenderCapabilities.transparency reports what the device resolved.
pub enum Transparency {
    /// Weighted blended OIT (McGuire and Bavoil 2013) with each pixel's nearest fragment at least 1/8 opaque kept exact (Maule et al. 2013); the layers behind it show as their weighted mean. Any two submission orders agree within half-float rounding. Without fragment storage writes, all are weighted.
    weighted,
    /// Per-pixel fragment lists: up to RenderOptions.transparencyLayers a pixel, sorted by depth (ties by a stable draw and primitive key) and composited exactly in any order. A pixel with more is resolved as weighted and counted (render dump transparency.fallbackPixels). Weighted where lists cannot run.
    linkedList,
}

/// An optional feature of the lit shaders that RenderOptions.without can leave out. Every lit shader (meshes, material shaders, clustered meshes, terrain, grass, water, scattered copies, lit particles) carries each one's code behind a runtime test, and its pipelines compile it whether or not a scene uses it. RenderCapabilities.without lists those the renderer was made without.
pub enum LitFeature {
    /// The weather on lit surfaces: og.WeatherState's wet ground, rain streaks, puddles, snow and dust, and the shore a sea's surf wets (og.Sea). Left out, surfaces stay dry; og.Weather's particles, fog and light still draw.
    surfaceWeather,
    /// The irradiance probes: GlobalIllumination's and IrradianceRegion's. Left out, none is traced or gathered, baked or live, and surfaces take the sky's light occluded by ambient occlusion alone; lightmaps still draw.
    gi,
    /// Rect lights (og.RectLight): left out, a rect light is not drawn, lights nothing and casts no shadow.
    areaLights,
    /// Decals (og.Decal): left out, none is drawn.
    decals,
    /// The caustics a water surface casts on what lies below it (og.Water.caustics): left out, none is drawn.
    caustics,
}

/// How the renderer is created for a game (GameDesc.render). The host reads it once, when it attaches the renderer.
#[og::desc]
pub struct RenderOptions {
    #[og::group("Antialiasing")]
    /// The antialiasing method; left out, tier (4x MSAA in a 2D project, TAA in a 3D one).
    pub antialias: Antialias,
    /// With TAA: contrast-adaptive sharpening in the tonemap, after depth of field and motion blur, 0 (none) to 1; the stronger of it and the post effects' sharpen applies. It never pushes a pixel past its neighbours' range.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub taaSharpen: f32,
    #[og::group("Display")]
    /// What the surface presents: left out (best), extended range and Display P3 where the surface and display offer them, else sRGB. capabilities.hdr and capabilities.wideGamut report the result; the tone curve and the UI's colours follow it.
    pub output: DisplayOutput,
    /// HDR reference white; 0 means 203 nits. Clamped to 80..1000. On Apple EDR and web, absolute display nits are unavailable: white follows OS SDR white and peakNits/paperWhiteNits sets relative headroom. On DXGI/Vulkan scRGB this sets absolute paper white. Read once at renderer creation.
    pub paperWhiteNits: f32,
    /// HDR target peak. Clamped to 80..10000 and at least paperWhiteNits; the tone curves end at peakNits / paperWhiteNits over SDR white, no further than the headroom the display reports (Apple EDR, Windows). 0 means 1000 nits where the display reports its headroom; where it reports none (the web, Linux) the curves then end at 2 times SDR white, and a peakNits of your own takes them further. Read once at renderer creation.
    pub peakNits: f32,
    #[og::group("Shadows and reflections")]
    /// The side of each of the directional light's cascade maps (RenderSettings.shadowCascades of them), in texels.
    #[og::default(2048)]
    #[og::min(256)]
    #[og::max(4096)]
    pub shadowMapSize: u32,
    /// How many planar reflections (og.Water.reflection planar, and the one RenderSettings.waterQuality high picks) draw at once. 1: the first asking; others reflect as if they did not ask, logged once. 2: a second in view mirrors too; shaders read the first's (`planar_reflection`). RenderCapabilities.planarReflections reports it.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(2)]
    pub planarReflections: u32,
    #[og::group("Transparency")]
    /// How blended surfaces are composited: weighted (the default) or the exact per-pixel lists where the device allows them.
    pub transparency: Transparency,
    /// With transparency linkedList: the fragments a pixel keeps and sorts exactly (0: 4), as far as the device's largest storage buffer holds them for every pixel at the render size; RenderCapabilities.transparency says whether the lists run at all.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(32)]
    pub transparencyLayers: u32,
    #[og::group("Shaders and debugging")]
    /// Optional lit features left out of every lit pipeline, on any host; empty (the default) builds them all. A scene using one left out draws as if it did not, logged once. Each name once, in any order. Read once, when the renderer is created; RenderCapabilities.without reports it.
    pub without: List<LitFeature>,
    /// A debug overlay from the first frame (og.debug.setView, the command channel's `debug:<view>`): none in a game, a view while building one. Not in publish builds.
    pub debugView: DebugView,
}

/// Leaf lighting. Zero keeps ordinary opaque-surface lighting; this does not enable glass transmission or change alpha coverage.
#[og::desc]
pub struct FoliageDesc {
    /// Attenuate backlighting by the red channel of roughnessMap (0 thin, 1 three optical depths). Does not change alpha coverage.
    pub thicknessFromRoughness: bool,
    /// Thin-leaf backlighting tinted by the base colour and attenuated by the light's shadow.
    #[og::min(0)]
    #[og::max(1)]
    pub translucency: f32,
}

/// A physically based metallic-roughness material with three.js MeshStandardMaterial parameter names.
/// It is og-render's reflected StandardMaterial field for field. Its tangents come from the model (the cook generates MikkTSpace ones where a glTF has none) or are generated when the geometry is made; normals follow a non-uniform scale correctly.
#[og::desc]
pub struct StandardMaterialDesc {
    #[og::group("Surface", "The metallic-roughness surface and its maps.")]
    /// The base colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The base colour texture.
    pub map: Option<Texture>,
    /// How metallic the surface is.
    #[og::min(0)]
    #[og::max(1)]
    pub metalness: f32,
    /// Metalness from the texture's blue channel (a glTF metallic-roughness texture, the same as roughnessMap's).
    pub metalnessMap: Option<Texture>,
    /// How rough the surface is.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub roughness: f32,
    /// Roughness from the texture's green channel.
    pub roughnessMap: Option<Texture>,
    /// A tangent-space normal map in glTF's tangent frame: red tilts towards +u, green up the image. Cook it with `texture { kind normal }` in its import settings (linear); a colour texture here is read wrong and is a warning in the log.
    pub normalMap: Option<Texture>,
    /// How strongly the normal map bends the normal, per tangent axis.
    #[og::default(1, 1)]
    pub normalScale: Vector2,
    /// A second normal map of the fine grain (pores, scratches, sand, weave) laid over normalMap up close, so a surface a metre from the eye does not go smooth. Cook it as normalMap. It suits a small even tile without marks of its own, which would show as a grid; normalMap itself works on stone, plaster and earth, and not on what has a pattern (bricks, boards, lettering). It fades out by itself with distance. Not drawn with transparent, alphaTest, stochastic or mapArray materials, a material shader or og.GroundCover copies.
    pub detailNormalMap: Option<Texture>,
    /// How strongly detailNormalMap bends the normal.
    #[og::default(1)]
    #[og::min(0)]
    pub detailNormalScale: f32,
    /// How often detailNormalMap repeats over one repeat of normalMap. A whole number keeps a tiling map's edges closed.
    #[og::default(8)]
    #[og::min(0)]
    pub detailRepeat: f32,
    /// How high the surface stands, from the texture's red channel: white is the mesh's own surface, darker lies under it. The maps then shift with the view as real relief would, near stones hiding the joints behind them (parallax occlusion): cobbles, rubble, brick, bark, deep planks. Read at map's offset and repeat times heightRepeat, so make the other maps match; cook it as linear data. The outline stays the mesh's. Its heights shade one another from the sun; lamps shine past them, and they cast nothing on what stands before the surface. It fades out where it spans few pixels, and is left out at RenderSettings.terrainQuality low, in reflections and other cameras, and with every material detailNormalMap is not drawn with.
    pub heightMap: Option<Texture>,
    /// How deep heightMap's black lies, as a share of one repeat of map: 0.03 of a 2 m tile is 6 cm. Past about 0.08 the steps begin to show at grazing angles.
    #[og::default(0.03)]
    #[og::min(0)]
    #[og::max(0.2)]
    #[og::unit(ratio)]
    pub heightScale: f32,
    /// How often heightMap repeats over one repeat of map. Leave it at 1 when the two show the same stones; another suits a height of its own, such as waves over a plain colour.
    #[og::default(1)]
    #[og::min(0)]
    pub heightRepeat: f32,
    /// Ambient occlusion from the texture's red channel.
    pub aoMap: Option<Texture>,
    /// How strongly aoMap darkens the ambient light.
    #[og::default(1)]
    #[og::min(0)]
    pub aoMapIntensity: f32,
    /// The emitted colour.
    pub emissive: Color,
    /// A multiplier on the emitted colour: emissive times it is the surface's own luminance in the frame's unit of light, 1 being 28 571 cd/m² (a white wall in the sun), so a 300 cd/m² screen is 0.01 and snow under a full moon about 0.000002. Under auto exposure a glow shows by how far it stands above the light round it: a night scene's signs and lamps take a night's magnitudes. og.GlobalIllumination's probes light the scene by it, a bare bulb's as a wall's, so a light placed in a glowing lamp adds to what the lamp's surface gives: take that off the light.
    #[og::default(1)]
    #[og::min(0)]
    pub emissiveIntensity: f32,
    /// The emitted colour texture.
    pub emissiveMap: Option<Texture>,
    /// A multiplier on image-based lighting.
    #[og::default(1)]
    #[og::min(0)]
    pub envMapIntensity: f32,
    #[og::group("Alpha and faces")]
    /// The opacity; below 1 only with transparent.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// Blend instead of writing opaque pixels, composited as RenderOptions.transparency says.
    pub transparent: bool,
    /// Above 0, discard pixels whose alpha is below this.
    #[og::min(0)]
    #[og::max(1)]
    pub alphaTest: f32,
    /// With MSAA (antialias msaa4), an alpha-tested material turns alpha into sample coverage instead of a hard cut at alphaTest, as three.js alphaToCoverage. Without MSAA it cuts half a pixel's change of alpha below alphaTest (where coverage reaches 0): an edge keeps a few more pixels.
    pub alphaToCoverage: bool,
    /// Which faces are drawn.
    pub side: Side,
    /// Shade with face normals.
    pub flatShading: bool,
    #[og::group(
        "Stylised",
        "Unlit, toon, rim, hit flash, dissolve and outline, all off at their defaults; og.MaterialStyle fills the ones a material leaves at their defaults (styled)."
    )]
    /// No lighting at all, as three.js MeshBasicMaterial: the colour (times map) plus emissive.
    pub unlit: bool,
    /// Cel shading, as three.js MeshToonMaterial: light is quantized by gradientMap (three built-in bands without one), and highlights are hard, on metal and on what is smoother than roughness 0.5 alone.
    pub toon: bool,
    /// The toon ramp: a texture whose first row maps the light's angle (left dark, right lit) to the light received, read without filtering.
    pub gradientMap: Option<Texture>,
    /// Rim light, caught where a curved surface turns away from the eye (linear): a share of the light that falls on it, so it dims in shade and takes a lamp's colour, and brighter with the sun behind. A flat face has none.
    #[og::default(1, 1, 1)]
    pub rimColor: Color,
    /// The rim light's strength; 0 is none.
    #[og::min(0)]
    pub rimIntensity: f32,
    /// How tight the rim is (higher: thinner).
    #[og::default(3)]
    #[og::min(0.1)]
    pub rimPower: f32,
    /// The colour a hit flash mixes towards (linear, may exceed 1).
    #[og::default(1, 1, 1)]
    pub flashColor: Color,
    /// How far the final colour is mixed towards flashColor (0 none, 1 flat): animate it per tick for a hit flash.
    #[og::min(0)]
    #[og::max(1)]
    pub flash: f32,
    /// The dissolved fraction: 0 whole, 1 gone. Pixels whose noise is below it are discarded (shadows too); the band just above glows with dissolveEdgeColor.
    #[og::min(0)]
    #[og::max(1)]
    pub dissolve: f32,
    /// The dissolve noise from the texture's red channel; without one, value noise over the object-space position.
    pub dissolveMap: Option<Texture>,
    /// How often dissolveMap repeats over the mesh's UV, on its own: map, heightMap and detailNormalMap keep theirs.
    #[og::default(1)]
    #[og::min(0)]
    pub dissolveRepeat: f32,
    /// The glowing edge (linear, usually above 1 so it blooms).
    #[og::default(4, 1.5, 0.375)]
    pub dissolveEdgeColor: Color,
    /// The width of the glowing band in noise units.
    #[og::default(0.0625)]
    #[og::min(0)]
    #[og::max(1)]
    pub dissolveEdgeWidth: f32,
    /// The frequency of the built-in noise (cells per object-space unit).
    #[og::default(4)]
    #[og::min(0)]
    pub dissolveScale: f32,
    /// This material's outline colour (linear), the same by day and at night: auto exposure does not scale it.
    pub outlineColor: Color,
    /// This material's hull outline width in pixels; 0 is none (PostEffects.outline outlines everything). It lines the silhouette, where one part passes in front of another and creases against other objects, never edges between its own faces; a face at a grazing angle is lined only where it ends.
    #[og::min(0)]
    #[og::max(31)]
    pub outlineWidth: f32,
    /// Whether og.MaterialStyle (a look's scene-wide stylised fields) reaches this material; false keeps it as declared under any look. A material with a physical lobe (any Physical layers field, or ior not 1.5) keeps that shading under the style's toon and takes the rest; its own toon still applies.
    #[og::default(true)]
    pub styled: bool,
    #[og::group(
        "Physical layers",
        "MeshPhysicalMaterial's fields under three.js's names and glTF's KHR_materials_* meanings, all off at their defaults; drawn on every backend, ignored by unlit and toon materials."
    )]
    /// A clear lacquer over the surface, as three.js MeshPhysicalMaterial.clearcoat: a second, 4 % reflective specular layer on the surface's normal before normalMap (car paint, varnished wood, wet plastic); 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub clearcoat: f32,
    /// How rough the clear coat is, as three.js MeshPhysicalMaterial.clearcoatRoughness.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub clearcoatRoughness: f32,
    /// The coat's strength from the texture's red channel, times clearcoat (MeshPhysicalMaterial.clearcoatMap).
    pub clearcoatMap: Option<Texture>,
    /// The coat's roughness from the texture's green channel, times clearcoatRoughness.
    pub clearcoatRoughnessMap: Option<Texture>,
    /// A tangent-space normal map of the coat alone; the base keeps normalMap (MeshPhysicalMaterial.clearcoatNormalMap).
    pub clearcoatNormalMap: Option<Texture>,
    /// How strongly clearcoatNormalMap bends the coat's normal, per tangent axis.
    #[og::default(1, 1)]
    pub clearcoatNormalScale: Vector2,
    /// Car paint, the whole of it by this one field: `{ color, carPaint: 1 }` is a clear lacquer over a base with metal flakes in it, polished and with the faint waviness ("orange peel") sprayed lacquer dries with, so that what stands in it ripples as it passes. Left out beside it, clearcoat is 1, clearcoatRoughness 0.03, metalness 0.5 and roughness 0.4; write any of them for another finish (metalness 0 a solid colour, clearcoat 0.3 and clearcoatRoughness 0.4 old, dull paint). The value is how wavy the lacquer is: 1 a car off the line, 0.2 one polished flat. The waves have their size in the mesh's own metres and fade where a pixel no longer shows them. 0, the default, is none of it. A material shader draws it without the waves.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub carPaint: f32,
    /// A velvet layer brightening grazing angles, as MeshPhysicalMaterial.sheen (KHR_materials_sheen): Estevez and Kulla's Charlie fibres with shadowing and a soft terminator, lit by the environment through its directional albedo, its light taken from the surface below. Strength times sheenColor; 0 none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sheen: f32,
    /// The sheen's colour (linear), times sheenColorMap; black is none.
    pub sheenColor: Color,
    /// How rough the sheen is: low keeps it to a thin rim, high spreads it over the surface.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sheenRoughness: f32,
    /// The sheen's colour from the texture's RGB (sRGB).
    pub sheenColorMap: Option<Texture>,
    /// The sheen's roughness from the texture's alpha channel.
    pub sheenRoughnessMap: Option<Texture>,
    /// How much light passes through, as MeshPhysicalMaterial.transmission (glass, water): drawn after the opaque scene, back to front with the transparent ones, it refracts what was drawn before it (not other transmissive or transparent objects), blurred by roughness; 0 is none. It keeps its reflections.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub transmission: f32,
    /// Transmission from the texture's red channel.
    pub transmissionMap: Option<Texture>,
    /// Fallback volume thickness in mesh units, scaled with it (KHR_materials_volume). 0 is a thin wall; positive marks a volume. Closed volumes use real entry-to-exit depth for refraction and absorption; open, off-screen or occluded exits use thickness times thicknessMap for both.
    #[og::min(0)]
    pub thickness: f32,
    /// Multiplies thickness by the texture's green channel where the engine cannot measure the volume's exit. Closed volumes use their real depth for both refraction and absorption instead.
    pub thicknessMap: Option<Texture>,
    /// The distance light travels in the volume before it is tinted to attenuationColor (world units); 0 is no absorption, three.js's Infinity.
    #[og::min(0)]
    pub attenuationDistance: f32,
    /// The colour white light becomes after attenuationDistance in the volume (linear).
    #[og::default(1, 1, 1)]
    pub attenuationColor: Color,
    /// The index of refraction (glTF KHR_materials_ior): the reflectance of a dielectric, ((ior - 1) / (ior + 1))^2 (4 % at 1.5), and how far transmission refracts.
    #[og::default(1.5)]
    #[og::min(1)]
    #[og::max(2.333)]
    pub ior: f32,
    /// Scales a dielectric's specular reflection (three.js MeshPhysicalMaterial.specularIntensity, glTF KHR_materials_specular); 1 is full Fresnel, 0 suppresses dielectric specular.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub specularIntensity: f32,
    /// Tints a dielectric's F0 specular reflection (three.js MeshPhysicalMaterial.specularColor, glTF KHR_materials_specular, linear).
    #[og::default(1, 1, 1)]
    pub specularColor: Color,
    /// Chromatic dispersion through a transmissive volume (three.js MeshPhysicalMaterial.dispersion, glTF KHR_materials_dispersion): splits refracted red, green and blue wavelengths; 0 is none.
    #[og::min(0)]
    #[og::max(10)]
    pub dispersion: f32,
    /// A thin-film interference layer, as MeshPhysicalMaterial.iridescence (soap bubbles, oil, beetle shells); 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub iridescence: f32,
    /// The film's index of refraction.
    #[og::default(1.3)]
    #[og::min(1)]
    #[og::max(2.333)]
    pub iridescenceIOR: f32,
    /// The film's thickness in nanometres: x where iridescenceThicknessMap is black, y where it is white and everywhere without the map (three.js's [100, 400]).
    #[og::default(100, 400)]
    pub iridescenceThicknessRange: Vector2,
    /// Iridescence from the texture's red channel.
    pub iridescenceMap: Option<Texture>,
    /// The film's thickness between iridescenceThicknessRange's ends from the texture's green channel.
    pub iridescenceThicknessMap: Option<Texture>,
    /// Stretches the specular highlight along a direction of the surface, as MeshPhysicalMaterial.anisotropy (brushed metal, hair, satin); 0 is none, 1 fully stretched. Needs the geometry's tangents (generated when it has none).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub anisotropy: f32,
    /// The stretch's direction from the tangent (+u) towards the bitangent.
    #[og::unit(rad)]
    pub anisotropyRotation: f32,
    /// The stretch's direction in red and green (-1 to 1 in the tangent frame, turned by anisotropyRotation) and its strength in blue, times anisotropy.
    pub anisotropyMap: Option<Texture>,
    /// How much of the diffuse light spreads under the surface before it leaves (skin, wax, marble, jade, milk): the shading softens past the terminator where the surface curves, and light from behind comes through thin parts (an ear, a finger): by thickness where set, else by how thick the shadow map of a light that casts shadows shows them to be. 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub subsurface: f32,
    /// How far light of the red, green and blue channel travels under the surface: skin's by default, red farthest.
    #[og::default(0.0037, 0.0014, 0.0007)]
    #[og::min(0)]
    #[og::unit(m)]
    pub subsurfaceRadius: Vector3,
    /// How much of the surface is strands of hair, running along v with their roots at the top of the image (turned by anisotropyRotation): a white highlight across them, a second in the hair's color nearer the tips, and with a thickness the light behind them comes through. 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub hair: f32,
    /// An eye: the radius of the iris in uv, round the centre of the uv square. The base colour within it lies under the cornea and is seen refracted by ior, so the iris has depth and stays in view from the side, and lights reach it through the cornea, which gathers them on the side of the iris away from each. Give it a clearcoat for the tears over it: the eye then reflects by that alone. 0 is no eye.
    #[og::min(0)]
    #[og::max(0.5)]
    pub irisRadius: f32,
    /// How deep the iris lies under the top of the cornea, in iris radii.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    pub irisDepth: f32,
    /// For a mesh of hairs, whiskers or wires, each a tube whose normals point straight out of it and whose uv x is its radius there in metres: the least width in pixels one draws at. A thinner one is drawn that wide and lets through as much more of what is behind it, so it fades with distance and does not break into dots. The material blends as transparent does. 0 is off; 1 to 2 keeps a line whole.
    #[og::min(0)]
    #[og::unit(px)]
    pub minWidth: f32,
    #[og::group("Texture arrays")]
    /// The base colour from layer mapLayer of a texture array (og.load.textureArray) instead of map, each Mesh picking its layer (Mesh.materialLayer), in one draw. With mapArray or normalMapArray, colour and normals come from arrays only (map and normalMap unread). Physical and shader materials take none.
    pub mapArray: Option<TextureArray>,
    /// The layer of mapArray drawn where the Mesh does not pick one (past the array's last layer: the last).
    pub mapLayer: u32,
    /// A tangent-space normal map from layer normalMapLayer of a texture array (linear: cook it with `kind normal`), the counterpart of mapArray.
    pub normalMapArray: Option<TextureArray>,
    /// The layer of normalMapArray read where the Mesh does not pick one.
    pub normalMapLayer: u32,
    #[og::group(
        "Texture transforms",
        "Every map samples TEXCOORD_0; a glTF transform's own texCoord (a second uv set) is not read, and the cook notes it."
    )]
    /// The uv offset map is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub mapOffset: Vector2,
    /// How many times map repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub mapRepeat: Vector2,
    /// The uv rotation of map, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub mapRotation: f32,
    /// The uv offset metalnessMap and roughnessMap (one glTF texture; a physical material's other maps and aoMap are packed with them and sampled here too) are sampled at, as mapOffset. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub metalnessMapOffset: Vector2,
    /// How many times metalnessMap and roughnessMap (and the maps packed with them, as metalnessMapOffset) repeat across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub metalnessMapRepeat: Vector2,
    /// The uv rotation of metalnessMap and roughnessMap (and the maps packed with them, as metalnessMapOffset), counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub metalnessMapRotation: f32,
    /// The uv offset normalMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub normalMapOffset: Vector2,
    /// How many times normalMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub normalMapRepeat: Vector2,
    /// The uv rotation of normalMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub normalMapRotation: f32,
    /// The uv offset emissiveMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub emissiveMapOffset: Vector2,
    /// How many times emissiveMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub emissiveMapRepeat: Vector2,
    /// The uv rotation of emissiveMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub emissiveMapRotation: f32,
    /// The uv offset aoMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub aoMapOffset: Vector2,
    /// How many times aoMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub aoMapRepeat: Vector2,
    /// The uv rotation of aoMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub aoMapRotation: f32,
    #[og::group("Wireframe")]
    /// Draw the edges of the mesh's triangles instead of its faces, as three.js Material.wireframe: one CSS pixel wide lines, unlit, depth tested, in the surface's colour along each edge (color × map × vertex colour + emissive × emissiveMap) or wireframeColor. Its meshes cast no shadow.
    pub wireframe: bool,
    /// With wireframe: only the mesh's feature edges, its open borders and the edges whose two faces meet at more than this angle (welded by position, so uv seams and split hard edges do not show): a box's 12 edges, nothing across a smooth sphere but where it ends. 0 is every triangle edge.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub wireframeAngle: f32,
    /// With wireframe: one colour for every edge (linear, above 1 blooms) instead of the colour the surface shows along it; black (the zero value) is the surface's.
    pub wireframeColor: Color,
    #[og::group(
        "Surface variation",
        "Authored surface aging, independent of the weather. Zero amounts leave the surface unchanged."
    )]
    /// Ground-up dirt cover. Its height is -TEXCOORD_0.v in metres before texture transforms: v=0 at the base, negative upwards, as generated buildings emit it.
    #[og::min(0)]
    #[og::max(1)]
    pub grime: f32,
    /// The linear colour of the dirt; black when omitted.
    pub grimeColor: Color,
    /// The height in metres at which ground-up dirt fades out, at the most: its edge is ragged, and rises and sinks along a wall as damp does. Zero disables grime and scuffs.
    #[og::min(0)]
    #[og::unit(m)]
    pub grimeHeight: f32,
    /// Snow that lies on it whatever the weather, on every copy, mesh and model of this material: a boulder in a snowfield, a roof in spring. It lies as og.WeatherState's does (what looks up first, thicker the more there is, ragged where it is thin), melts back first on the side of the noon sun, and the stone under its edge is wet; where it stands in an og.Terrain the ground has banked up against its shaded side (a `seamWidth` above 0). 0.3 a cap on the top, 0.7 all but the steep sides. It needs no og.WeatherState and takes none of `weathering`.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub snow: f32,
    /// Dry rain-run stains on vertical surfaces, fixed in world space, even with weathering 0 and no WeatherState. On an opaque mesh a vertex alpha under 1 gathers them, and og.WeatherState's rain, there: 1 less it is how much runs down from a ledge above, as the walls of generated buildings carry it under their sills, courses and eaves.
    #[og::min(0)]
    #[og::max(1)]
    pub stains: f32,
    /// How much of its coat is rubbed and knocked off near the ground, within grimeHeight: patches of what lies under it, rough sand and lime of its own brightness.
    #[og::min(0)]
    #[og::max(1)]
    pub scuffs: f32,
    /// Histogram-preserving randomized tiling strength for ordinary 2D maps (not mapArray or normalMapArray). Fades to ordinary mip sampling under minification. Keep it zero on structured facade modules, lettering and atlases.
    #[og::min(0)]
    #[og::max(1)]
    pub stochastic: f32,
    #[og::group("Leaves, paint and weather")]
    /// Leaf shading; omitted parameters keep their values on updateMaterial. The reflected foliage scalar is the translucency.
    pub foliage: FoliageDesc,
    /// How much of its detail the painterly filter (Stylise.paintRadius) keeps on this material, times Stylise.paintDetail: 0 painted at the full radius, 1 kept as drawn (a face, a hand, a sign's lettering).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub paintDetail: f32,
    /// How much og.WeatherState reaches this material: its wetness, rain streaks, puddles, snow and dust (1 all of it, 0 none). 0 for what the weather never touches: an indoor floor seen through a door, a screen, a hero kept clean, a surface a game wets itself; between for a coat that sheds some.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub weathering: f32,
    #[og::group("Seam with the ground and what it touches")]
    /// How far up it the ground climbs where a Mesh, Model or GroundCover copy of this material that blends (their `seam`) stands in an og.Terrain: within this height its foot takes the ground's colour, normal and roughness, whole along a low line where they meet and in crumbs above, fewer the higher, so a wall, a rock or a prop has no hard line round it. Against a wall dark, earthy ground is damp: darker, its crumbs sticking higher. Pale ground (sand, dust, concrete, snow) lies in a plain low heap, its own colour, unless og.Terrain.moisture nears 1. Never more than a quarter of how far the object rises over the ground, so what lies on it (gravel, leaves, paving, in one mesh or many) keeps its look. 0 keeps the hard edge, as a transparent, cut-out (alphaTest) or foliage (foliage.translucency) material and one with an outline always do. Wider suits soft ground (0.3: a boulder in deep grass, a drift), narrower dressed stone on paving (0.05). It is also how far from the line two objects that `join` (SeamMode) blend, up to 0.32.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(m)]
    pub seamWidth: f32,
    /// How much of the ground shows at that foot: 1 all of it where they meet, 0.5 a dusting of its colour, 0 none.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub seamStrength: f32,
}

/// Whether an object's foot blends into the og.Terrain it stands in, and whether it runs into the objects it touches, over its material's seamWidth (StandardMaterialDesc). Drawn in the main view alone, where the frame has a depth prepass (ambient occlusion, reflections, temporal anti-aliasing or the physical sky's air each bring one): reflections, probes, other cameras and a frame without one keep the hard edge, and so does what stands under water. Drawing only: the simulation never reads it.
pub enum SeamMode {
    /// Blends what stands still and keeps the edge of what moves: nothing under a dynamic or kinematic og.RigidBody or an og.CharacterController (its own or a parent's) blends, nor a posed, crowd or fractured model or one with og.Weathered, and what moves or turns after it was first drawn loses its seam over half a second and does not get it back. That is remembered from the frames drawn, not kept in the world: after a load or a restart a thing starts blended again wherever it stands, so set `off` on what the game moves now and then (a door, a lift, a crate to push). An og.Mesh of an og.render.rockGeometry, or of a BufferGeometryDesc that `joins`, blends as `join` does.
    auto,
    /// Blends even where it moves: a boulder rolled into place, a wall that rises from the ground. A posed, crowd or fractured model or one with og.Weathered still keeps its edge.
    on,
    /// Keeps its hard edge.
    off,
    /// Blends into the ground as `auto` does, and runs into whatever else has `join` where the two touch, whatever their materials: each side takes some of the other's lit colour, half at the line and none a seamWidth from it (32 cm at most, and a quarter of the object's height), so two boulders or a boulder and a cliff have no hard line between them. The cliffs of a generated og.Terrain have it by themselves, over 0.15 m; a riverbed's boulders do not. For stone, earth, snow and other surfaces without a regular pattern: brick courses, boards, tiles and lettering show doubled beside the line. Where the other side is hidden or off the screen the blend narrows to none. Two objects at the very same position and turn (meshes modelled in place, all at the origin) count as one and keep their line.
    join,
}

/// A SeamMode field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SeamMode)]
pub struct SeamMode;

/// Draws a geometry with a material at the entity's MatrixWorld, as a three.js Mesh.
/// The material is a handle from og.render.standardMaterial or from a loaded glTF (GltfInfo.materials); its StandardMaterialDesc maps to the renderer as that struct's docs say.
#[og::component]
pub struct Mesh {
    /// The geometry.
    pub geometry: Geometry,
    /// The material.
    pub material: Material,
    /// Cast shadows, as three.js Object3D.castShadow: drawn into the sun's cascades and the shadowed lights' maps. On by default. A mesh whose material blends (transparent without alphaTest), transmits or is unlit casts none, even where this says true: light passes it, or it is a glow or a backdrop. A solid mesh round a light, such as a lampshade no light should be shut in by, or a slab laid flat as a decal, says false.
    #[og::default(true)]
    pub castShadow: bool,
    /// Receive shadows, as three.js Object3D.receiveShadow: darkened where the sun's cascades and the shadowed lights' maps say something stands between it and the light. On by default (three.js's is off). false lights it as if unshadowed by every light, while it still casts as castShadow says.
    #[og::default(true)]
    pub receiveShadow: bool,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
    /// A hit flash on this mesh only: the lit colour mixed towards flashColor by this much (og.tween.flash fades it out). Carried with its transform to the lit shaders, as og.Model's, so a flashing mesh is one draw with the other meshes of its geometry and material, and the amount is continuous.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub flash: f32,
    /// The flash's linear colour, 0 to 1 a channel (8 bits a channel).
    #[og::default(1, 1, 1)]
    pub flashColor: Color,
    /// The texture-array layer this mesh's material reads (StandardMaterialDesc.mapArray and normalMapArray), in place of the material's mapLayer and normalMapLayer: one material, one draw, a layer per mesh (a tile set, a crowd's skins). -1 keeps the material's layers; a material without arrays ignores it.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub materialLayer: i32,
    /// Whether its foot blends into the ground it stands in, and it into what it touches: auto (the default) blends the foot of what stands still, and rocks (og.render.rockGeometry) into each other.
    #[og::default(auto)]
    pub seam: SeamMode,
    /// Three.js layers, as Object3D.layers.mask: bit n set puts it on layer n. A camera (og.Camera, og.CameraView, og.Mirror) draws it when their masks share a bit, and og.render.raycast tests it when its own `layers` does. Shadow maps take every caster whatever its layers.
    #[og::default(1)]
    pub layers: u32,
}

/// How a light may change while the game runs, as Unreal's light mobility: which of its light og bake lightmaps bakes into its scene's lightmaps and irradiance regions, and which the renderer draws every frame.
pub enum LightMobility {
    /// Moves or changes in any way: drawn whole every frame, and none of its light is baked.
    movable,
    /// Stays where it is; its colour and intensity may change. Drawn every frame, the light it bounces baked. The default.
    stationary,
    /// Never moves or changes: its direct light is baked too, and while its scene's bake is drawn the renderer leaves it out. Unbaked, it draws as stationary. Under a running og.DayNight a DirectionalLight is movable.
    r#static,
}

/// A LightMobility field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = LightMobility)]
pub struct LightMobility;

/// The sun: parallel light along the entity's local -Z (aim it with transform.lookAt, as a camera). One is drawn, the brightest, with RenderSettings.shadowCascades shadow cascades (3 by default). Where the 3D world draws its sky (RenderSettings.sky) it is og.Sky's sun: its direction places the sun in the sky (og.DayNight moves it with the clock), and its colour and strength on the land are the sun's after crossing the air (white and bright overhead, reddened and dimmer low down, gone once it has set, when og.Sky's moon takes the light over); intensity and color only scale and tint that light, and the sky drawn and the air in front of the scene follow them. Without the sky (a 2D world, or RenderSettings.sky off) it is a plain light of color times intensity suns. Two within 1.5x of each other hand over smoothly.
/// Without one, the renderer's default sun (40 degrees above the horizon and to the side, intensity 1) lights the scene.
#[og::aliases("sun, directional light, Godot DirectionalLight3D")]
#[og::component]
pub struct DirectionalLight {
    /// A tint on the sun's light above the air (white: the sun's own 5800 K).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How bright, in suns: 1 is the real sun's light above the air (og_render SUN_ILLUMINANCE), so a clear noon is lit as one. Not three.js's intensity: a three.js scene's 3 is a sun three times too bright here.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// How the light may change while the game runs: what og bake lightmaps bakes of it and what is drawn every frame (stationary, the default; movable; static).
    #[og::default(stationary)]
    pub mobility: LightMobility,
    /// Cast shadows through the cascades (RenderSettings.shadowCascades), as three.js Light.castShadow.
    #[og::default(true)]
    pub castShadow: bool,
    /// How far from the camera shadows reach; they fade over the last tenth. Smaller is sharper.
    #[og::default(200)]
    #[og::min(1)]
    #[og::unit(m)]
    pub shadowDistance: f32,
    /// The light's angular radius: its shadows' penumbra widens by its tangent per metre between caster and receiver (sharp where they touch) under RenderSettings.shadowFilter layered. 0.27 is the real sun's; 0 a point. A wider source, not higher graphics quality.
    #[og::default(0.27)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(deg)]
    #[og::tunable]
    pub angularRadius: f32,
}

/// A light shining in every direction from the entity's position, as three.js PointLight. Its radiance at distance d is color * intensity / (d^2 + radius^2), faded smoothly to zero at distance.
/// Lights are clustered (Forward+): each pixel shades only the lights whose distance reaches it. Up to MAX_LIGHTS in view are drawn (MAX_CLUSTER_LIGHTS a screen cluster), the brightest at the camera kept; RenderSettings.shadowedLights chooses how many with castShadow get shadows, the brightest first.
#[og::aliases("omni light, point light, lamp, bulb, Godot OmniLight3D")]
#[og::component]
pub struct PointLight {
    /// The light's linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Luminous intensity: the radiance at one metre for a zero-radius source, before the distance fade. In the frame's unit of light, where og.DirectionalLight.intensity 1 is the sun, 1 is 28 571 cd. A candle is 0.000035, a torch 0.002, a camp fire or a bright bulb 0.01 (the default), a 1000 cd street lamp 0.035. Those magnitudes suit a night and a room under auto exposure, the moonlit land still seen round the light; a lamp of 10 is all the exposure sees there, the sky and the land black round it. Beside full daylight, or under a manual exposure set for it, a lamp that small is lost, as a real one is: write 5 to 20 for a light meant to show there.
    #[og::default(0.01)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Where the light reaches zero, as three.js PointLight.distance (never infinite here).
    #[og::default(10)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The spherical source radius: softens near-source falloff and widens specular highlights. Zero keeps a point source; independent of distance and shadow softness.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// How far from the camera it still lights, fading out over the last fifth; 0: from anywhere. For one of a town's many lamps, whose glowing glass is all that shows from afar: a light not drawn costs a frame nothing.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub drawDistance: f32,
    /// On only while the sun is down, coming on as it sets at the hour og.WindowLight's windows do: by og.DayNight's clock, else by how high the scene's og.DirectionalLight stands. For a street's lamps, which at noon light nothing one sees and cost what they do at night; a light that is off costs a frame nothing.
    pub nightOnly: bool,
    /// Cast shadows: six cube faces of the shadow atlas, those the camera can see drawn.
    pub castShadow: bool,
    /// A light cookie projected all around the light: six square faces stacked top to bottom as +X, -X, +Y, -Y, +Z, -Z, six times as tall as wide (a KTX2 cube's face order, a cube map's orientation, world axes). The light's colour is multiplied by the texel its direction meets. 0 is none.
    pub cookie: Texture,
    /// How the light may change while the game runs: what og bake lightmaps bakes of it and what is drawn every frame (stationary, the default; movable; static).
    #[og::default(stationary)]
    pub mobility: LightMobility,
}

/// A cone of light along the entity's local -Z, as three.js SpotLight.
#[og::component]
#[og::aliases("lighthouse beam, searchlight, floodlight, headlight, torch beam, stage light")]
pub struct SpotLight {
    /// The light's linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Luminous intensity on the axis: the radiance at one metre for a zero-radius source, before the distance fade, in og.PointLight.intensity's unit (1 is 28 571 cd). A ceiling spot is 0.03, a strong torch 0.1 (the default), a car's dipped headlight 0.7, a stadium floodlight 10 and up; as with og.PointLight, a light meant to show beside full daylight takes 5 to 20.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Where the light reaches zero.
    #[og::default(10)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The spherical source radius: softens near-source falloff and widens specular highlights. Zero keeps a point source; independent of distance and shadow softness.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// The half-angle of the outer cone, as three.js SpotLight.angle.
    #[og::default(0.5236)]
    #[og::min(0)]
    #[og::max(1.5708)]
    #[og::unit(rad)]
    #[og::tunable]
    pub angle: f32,
    /// The fraction of the cone over which the light fades out, as three.js SpotLight.penumbra.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub penumbra: f32,
    /// Cast a shadow map.
    pub castShadow: bool,
    /// A light cookie, as three.js SpotLight.map: the texture projected along the cone (its centre on the axis, its edges at the outer angle, its top towards world up), multiplying the light's colour. 0 is none. A shadowed spot keeps its shadow over the pattern.
    pub cookie: Texture,
    /// How the light may change while the game runs: what og bake lightmaps bakes of it and what is drawn every frame (stationary, the default; movable; static).
    #[og::default(stationary)]
    pub mobility: LightMobility,
}

/// The curve from the lit HDR image to the display, as three.js toneMapping. RenderSettings.toneMapped false clamps instead, whichever is chosen.
pub enum ToneMapping {
    /// ACES (the fitted filmic curve), as three.js ACESFilmicToneMapping.
    aces,
    /// AgX (Blender 4's and three.js AgXToneMapping's fit), the default: bright saturated lights go to white instead of skewing hue, keeping their hue further up than under ACES. RenderSettings.agxContrast and agxSaturation set its look. Middle grey is darker than under ACES; auto exposure's key is set for it.
    agx,
    /// No curve: the exposed linear colour is clamped to 0..1, so 2D colours come out exactly as authored at exposure 1 (the same as toneMapped false).
    none,
    /// Khronos PBR Neutral, as three.js NeutralToneMapping: colours up to about 0.8 come out as authored (a white-lit base colour shows as the colour picked), only brighter ones roll off to white. For product shots and saturated stylised colour that ACES would darken and shift.
    neutral,
}

/// A ToneMapping field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ToneMapping)]
pub struct ToneMapping;

/// A graphics preset: a row of RenderSettings' quality fields that og.render.applyQuality writes (its doc has the table). A settings page offers the three.
pub enum GraphicsQuality {
    /// The full frame without the near-field bounce (screenSpaceGi), with medium terrain shading, coarser clouds and staggered, half-size shadow maps.
    medium,
    /// The cheapest frame: two shadowed lights, half-size shadow maps, no far shadow (farShadows), fog lit in closed form, hard particles at half emission, half as many og.Vfx, no HDR bloom, SSR, ambient occlusion or screen-space GI. Probe GI remains allowed with one cascade of 32 rays. FXAA for MSAA, the terrain's low shading, the water's low row (waterQuality); if re-enabled, half-resolution AO and half the reflection and fog steps.
    low,
    /// The full frame refined: FSR 3.1 at every render scale, shadow maps at twice their side, ambient occlusion and the near-field bounce (screenSpaceGi) at PostEffects.aoResolution, twice PostEffects.ssrSteps, twice the volumetric fog's slices (or raymarch steps), twice the og.Vfx drawn at once and the water's high row (waterQuality).
    high,
}

/// A GraphicsQuality field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = GraphicsQuality)]
pub struct GraphicsQuality;

/// What the terrain's shading spends (RenderSettings.terrainQuality), cheapest first.
pub enum TerrainQualitySetting {
    /// Each layer read once (no hex-tiling), no macro relief or detail normals, a stamp's sky in half the directions; and no material's heightMap shifts its maps.
    low,
    /// Hex tiles blended only along their seams, the macro relief's three largest sizes, no detail normals.
    medium,
    /// Whole hex-tiling, six relief sizes and the layers' detail normals.
    high,
}

/// A TerrainQualitySetting field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = TerrainQualitySetting)]
pub struct TerrainQualitySetting;

/// The resolution RenderSettings.aoResolution draws ambient occlusion at.
pub enum AoResolutionSetting {
    /// PostEffects.aoResolution's: the game's choice.
    postEffects,
    /// Full resolution whatever PostEffects.aoResolution says: about four times the cost of half.
    full,
    /// Half resolution whatever PostEffects.aoResolution says (the low preset).
    half,
}

/// An AoResolutionSetting field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AoResolutionSetting)]
pub struct AoResolutionSetting;

/// The preset RenderSettings' quality fields were last written with (RenderSettings.quality).
pub enum QualityPreset {
    /// No preset applied: the fields are their defaults or the game's own.
    none,
    /// og.render.applyQuality(world, "low").
    low,
    /// og.render.applyQuality(world, "medium").
    medium,
    /// og.render.applyQuality(world, "high").
    high,
}

/// A QualityPreset field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = QualityPreset)]
pub struct QualityPreset;

/// The frame's look after lighting: environment light, sky, bloom, exposure metering and tone mapping, and what the frame may cost: the quality fields (shadowFilter to upscaler) that og.render.applyQuality sets from a graphics preset. Read after each tick; it never feeds back into the simulation. Camera.exposure is the manual exposure.
#[og::resource]
pub struct RenderSettings {
    #[og::group("Sky")]
    /// Draw the procedural sky behind the scene instead of Camera.background (with an og.Environment map set, the map). Initially false in a 2D project.
    #[og::default(true)]
    pub sky: bool,
    #[og::group("Bloom")]
    /// Light above the threshold bleeds into its surroundings. Initially false in a 2D project.
    #[og::default(true)]
    pub bloom: bool,
    /// Brightness after exposure where bloom starts; 1 is display white.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub bloomThreshold: f32,
    /// Softens the threshold over threshold plus or minus knee; 0 is a hard cut.
    #[og::default(0.5)]
    #[og::min(0)]
    pub bloomKnee: f32,
    /// How much blurred light is added back. Origin's bloom normalizes the pyramid by its level count: 0.3 adds 30% of a broad constant filtered highlight at every target size.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::tunable]
    pub bloomIntensity: f32,
    #[og::group("Exposure and tone mapping")]
    /// Meter every frame, mostly by the light arriving at the camera (autoExposureIncident), to a key that follows that light as an eye does: a clear noon is drawn bright, its clouds near white, an overcast day a little under it and a lit interior a stop under it (a snowfield stays white, coal black); a view dimmer than about 30 cd/m² (a room by one small lamp, dusk) is opened up only part of the way, so it stays dim, and a moonlit or starlit night is drawn in the eye's bluish night vision (colours fade below about 3 cd/m²), darker than a day. A light far brighter than the view was a moment ago (a lightning stroke, a step out of a tunnel) is shown at most a stop and a half over that, never as a white screen, while the exposure adapts at its speeds. Camera.exposure applies as compensation. With both adapt speeds 0 the exposure is the frame's own; otherwise it adapts from the exposure metered on the first frame after the first tick, so hosts draw alike.
    #[og::default(true)]
    pub autoExposure: bool,
    /// The least exposure auto exposure applies, in stops (EV: the image times 2^EV, Camera.exposure's compensation included): a very bright view is darkened no further.
    #[og::default(-10)]
    #[og::min(-20)]
    #[og::max(20)]
    #[og::tunable]
    pub autoExposureMin: f32,
    /// The most exposure auto exposure applies, in stops (EV, compensation included): a dark view is brightened no further. The default, 24, stops a stop short of what a clear moonless night's light asks (starlight and airglow, under 0.001 lux: 10⁻⁸ of a clear noon's), as an eye does: starlight stays darker than moonlight, which the meter's key still keeps darker than a day and the eye's night vision draws in the rods' bluish grey (below about 3 cd/m² the colours fade). Below autoExposureMin it is taken as autoExposureMin.
    #[og::default(24)]
    #[og::min(-24)]
    #[og::max(30)]
    #[og::tunable]
    pub autoExposureMax: f32,
    /// The darkest share of the frame auto exposure leaves out of its meter, 0 to 1: with autoExposureHigh a window over the pixels from darkest to brightest whose mean luminance it meters. The defaults, 0.1 and 0.95, leave the darkest tenth and the brightest twentieth out, so a muzzle flash or the sun's disc does not darken the frame; 0 and 1 meter every pixel; a window holding nothing (autoExposureHigh not past it) meters them all.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub autoExposureLow: f32,
    /// Where the brightest share auto exposure leaves out of its meter starts, autoExposureLow to 1 (see autoExposureLow).
    #[og::default(0.95)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub autoExposureHigh: f32,
    /// How much less auto exposure's meter counts the frame's edges than its middle, 0 (every pixel alike) to 1 (the edges' midpoints and the corners not at all), falling with the square of the distance from the middle. The default, 0.5, meters the middle, where the subject is, more than a wide sky along the top.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub autoExposureCentre: f32,
    /// How much auto exposure meters the light on visible surfaces rather than their rendered colours, 0 to 1. It samples a middle-grey (18%) surface under the sun, local lights, their shadows, the sky and bounced light; without visible surface samples it meters at the camera. This keeps bright snow from being exposed as grey. Emitters brighter than a white surface and the background could explain give more weight to the rendered frame. The default is 0.7; 0 meters the frame alone.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub autoExposureIncident: f32,
    /// How far auto exposure brings the day outside down to a room seen with it, 0 to 1. Under a roof that hides most of the sky, by day, what stands outside the windows and doors is shown a little brighter than the room, its sky and scenery with their own contrast, and the room as it is without; the eye takes half a second to it as it goes in or out, and none at a camera cut. 1, the default, does so whole; 0 gives the frame one exposure, and a window far brighter than its room is white with a wide glow. Nothing changes out of doors, at night, or without the light field of og.GlobalIllumination, which tells a roof.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub autoExposureOutside: f32,
    /// How fast auto exposure rises when the view gets darker, in EV per second of game time: each drawn frame moves it by at most the speed times the ticks since the last drawn frame, never by the wall clock, easing in over the last 1.5 EV (exponentially, so it settles without a visible stop); 0 is instant. Snapshots and probe sweeps carry the adapted exposure.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(evPerSecond)]
    #[og::tunable]
    pub adaptSpeedUp: f32,
    /// How fast auto exposure falls when the view gets brighter, in EV per second of game time, easing in as adaptSpeedUp does; 0 is instant.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(evPerSecond)]
    #[og::tunable]
    pub adaptSpeedDown: f32,
    /// The colour a night fades into under autoExposure, as the eye loses its colours in the dark (linear; its brightness does not count). The default is the pale blue-grey of a photographed moonlit night.
    #[og::default(0.78, 0.9, 1.15)]
    pub nightColor: Color,
    /// How far a night's shade sinks below its moonlight under autoExposure: 0 as it is lit, 1 a painted night, a deep sky and shade in nightColor while what the moon lights stays pale and bright. Its darkest parts are lifted to nightColor, so nothing goes black. Lamps and lit windows keep their own colours.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub nightDepth: f32,
    /// Tone mapping by toneMapping; false clamps, so 2D colours come out exactly as authored at exposure 1.
    #[og::default(true)]
    pub toneMapped: bool,
    /// Which curve tone maps the frame while toneMapped is true: agx (the default), aces, neutral or none. A 2D project initially uses none; an orthographic camera in a 3D project still uses agx.
    #[og::default(agx)]
    pub toneMapping: ToneMapping,
    /// The contrast of the agx curve, 0.5 to 2: higher deepens shadows and lifts highlights, lower flattens both. Middle grey keeps its brightness, so exposure needs no change with it. 1 is AgX alone, flat as a log image; 1.35 with agxSaturation 1.4 is Blender's Punchy, for a graphic or stylised look. The other curves ignore it.
    #[og::default(1.15)]
    #[og::min(0.5)]
    #[og::max(2)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub agxContrast: f32,
    /// The saturation of the agx curve, 0 (grey) to 2: applied inside the curve, so bright colours still go to white. The default keeps skin and leaves about as colourful as they are lit; 1 is AgX alone, paler. PostEffects.saturation grades the finished image instead, under any curve. The other curves ignore it.
    #[og::default(1.15)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub agxSaturation: f32,
    /// A multiplier on every camera's Camera.exposure, as three.js renderer.toneMappingExposure is one for the whole frame: a look's brightness without touching the cameras; 1 leaves them as they are. With autoExposure off it holds one exposure for every hour: a value for the day draws a night black, and 16 here times 16 on the camera is still too little for one. To hold a night's, keep autoExposure on and give autoExposureMin and autoExposureMax the same stops (20 for a rainy midnight).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub exposure: f32,
    #[og::group("Scene")]
    /// A multiplier on every model's projected level-of-detail error (og.Model.lodBias multiplies it again): a level is drawn while its error, measured by the cook against the full mesh, covers under a pixel. 1 is the engine's choice, 2 keeps full meshes twice as far; 0 draws every model in full.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub lodBias: f32,
    /// The least a point or spot light may add to a pixel and still be drawn there, as a share of white in the exposed frame: a lamp too faint to see costs its shading and its shadow for nothing. The default is an eighth of an 8-bit step at middle grey; 0 draws every lamp as far as it reaches.
    #[og::default(0.0005)]
    #[og::min(0)]
    #[og::max(0.1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub lightCutoff: f32,
    /// Draw the baked lighting of the scenes that have it (og bake lightmaps): static models with their lightmaps, everything else inside an IrradianceRegion with its probes. False draws every scene as if unbaked, its ambient light from the sky or the environment map.
    #[og::default(true)]
    pub bakedLighting: bool,
    #[og::group(
        "Quality",
        "The fields og.render.applyQuality writes from a graphics preset."
    )]
    /// The graphics preset og.render.applyQuality last wrote into the quality fields below (shadowFilter to upscaler), or none. A record for the settings screen and the probe: the renderer reads the fields, never this, so a field the game sets after the preset is drawn as set.
    pub quality: QualityPreset,
    /// How lit surfaces filter shadows: hard (low), soft (medium, the default) or layered (high).
    #[og::default(soft)]
    pub shadowFilter: ShadowFilter,
    /// Allow RenderSettings.bloom to draw. Low disables the HDR bloom chain; medium and high allow it. The scene's bloom switch and settings are kept, and authored 2D glow is independent.
    #[og::default(true)]
    pub bloomEnabled: bool,
    /// At most this many point, spot and rect lights cast shadows in a frame, the brightest at the camera kept (RenderCapabilities.maxShadowedLights caps it); 0 casts none. The high preset keeps 16, medium 8, low 2. The directional light's cascades are not counted.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(16)]
    pub shadowedLights: u32,
    /// The directional light's shadow cascades, 1 to 4: more cover the same shadowDistance with finer shadows near the camera, at one more shadow pass and one more map each. The high preset draws 4; medium and low draw 2. Changing it makes the cascade maps again at the next frame.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(4)]
    pub shadowCascades: u32,
    /// Spread moving shadows across frames: refresh one stable directional cascade per frame. A cascade that moves or whose static casters change refreshes immediately. Moving shadows can lag by up to shadowCascades minus one frames. Low and medium set true; high and the default refresh every frame.
    pub shadowCascadesSliced: bool,
    /// The shadow atlas at this fraction of its full side: the cascades' (RenderOptions.shadowMapSize, 2048 texels by default), a local light's view a quarter of it, within 64 texels and the device's limit (and 4096). Low and medium set 0.5, high 2. Changing it remakes the atlas next frame.
    #[og::default(1)]
    #[og::min(0.125)]
    #[og::max(4)]
    pub shadowMapScale: f32,
    /// The sun's shadow past shadowDistance: the static meshes within about a kilometre of the camera cast into a square half the shadow atlas's side (1024 texels at the default shadowMapScale), drawn again only when the camera crosses a seventy-metre cell or a static mesh in it changes; the terrain shades itself there by its horizon. Medium and high draw it, low does not. Changing it remakes the atlas next frame.
    #[og::default(true)]
    pub farShadows: bool,
    /// og.Fog and og.FogVolume are drawn by the volume, with light shafts and the local lights in them, and so is the sun's light under an og.Water (its shafts, where it has caustics); false lights og.Fog in closed form (the sun unshadowed and the sky), draws no og.FogVolume and the water's light even. The glow of the local lights in the water is drawn either way.
    #[og::default(true)]
    pub volumetricFog: bool,
    /// Spread live sky capture and filtering over 13 rendered frames instead of completing each frame. Low sets true; medium, high and the default keep false so terrain ambient and reflections follow the current sky. Slicing lowers peak GPU cost but retains older lighting during fast sky changes.
    pub skyCaptureSliced: bool,
    /// Particles fade against the scene behind them (their emitter's softDistance, else half of each billboard's radius); false draws them hard-edged and asks no depth prepass for them.
    #[og::default(true)]
    pub softParticles: bool,
    /// Every particle system's emission times this (0 to 1); an emitter left with fewer than 8 particles alive at once keeps more, so a flash or a ring stays whole. The low preset draws 0.5. Drawing only: particle events and collisions are the full emitter's.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub particleEmission: f32,
    /// At most this many composed effects (og.Vfx) drawn at once: drop lower priority first, then one-shots before loops, smaller significanceRadius projection bands before larger ones, then older starts. dump_render.vfx.limited reports significance: 0 outside near/far, 1 under 2% view height, 2 between, 3 at least 10%. 64; low 32, high 128. Drawing only: events, shakes and sounds still come.
    #[og::default(64)]
    pub maxVfx: u32,
    /// Particle slot budget (the emitters' maxParticles, summed) among the og.Vfx drawn: same priority as maxVfx. A single remaining oversized effect scales its emission, not its allocation. 65536; the low preset 32768, high 131072.
    #[og::default(65536)]
    pub maxVfxParticles: u32,
    /// PostEffects.ssr draws; false leaves smooth surfaces the reflection probes' and the environment's reflection. PostEffects keeps its settings either way.
    #[og::default(true)]
    pub screenSpaceReflections: bool,
    /// How many og.ReflectionProbe components a frame draws, each a layer of the reflection atlas: the scene's nearest the camera first, within RenderCapabilities.reflectionProbes (16 on the full tier, 8 in WebGPU's compatibility mode and the mini-game tier, 4 on GL); the rest are not drawn. The high preset keeps 16, medium 8, low 4. Changing it or reflectionSize makes the atlas again next frame and draws every probe's capture again.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(16)]
    pub reflectionLayers: u32,
    /// The side of the reflection atlas's layers in texels (32 to 1024, rounded up to a power of two): the environment's and every reflection probe's reflection, mirror-sharp at it and blurred by roughness below. The high preset draws 256, medium and low 128.
    #[og::default(128)]
    #[og::min(32)]
    #[og::max(1024)]
    pub reflectionSize: u32,
    /// Screen-space contact shadows for the sun and the three nearest shadowed point and spot lights, including while screen-space GI runs: where a caster meets its receiver closer than a shadow map resolves. High and medium enable them; low disables them. Lights with castShadow false get none.
    #[og::default(true)]
    pub contactShadows: bool,
    /// Reflection ray resolution: postEffects keeps PostEffects.ssrResolution (medium), full traces every pixel (high), half a quarter of them. Low disables SSR but keeps half for an explicit re-enable. The game's SSR switch and roughness limit are unchanged.
    pub ssrResolution: AoResolutionSetting,
    /// PostEffects.ao darkens creases; false draws none. PostEffects keeps its settings either way.
    #[og::default(true)]
    pub ambientOcclusion: bool,
    /// og.GlobalIllumination's near-field bounce from screen-space rays over its probes (the detail they are too coarse for, within one probe spacing), at aoResolution: a full-screen pass and a denoiser. On by default and in the high preset; false turns it off, and low and medium keep the probes alone, which shade every surface.
    #[og::default(true)]
    pub screenSpaceGi: bool,
    /// og.GlobalIllumination's cascades of probes, each doubling their reach ahead of the camera; past them the sky lights surfaces occluded by ambient occlusion alone. Low 1, medium 3, high 4.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(4)]
    pub giCascades: u32,
    /// The rays a probe casts each time it is relit, og.GlobalIllumination's and a live IrradianceRegion's: fewer cost less and settle noisier over more frames. Low 32, medium 64, high 96.
    #[og::default(64)]
    #[og::min(32)]
    #[og::max(256)]
    pub giRays: u32,
    /// The resolution ambient occlusion is searched at: postEffects (the default) draws PostEffects.aoResolution; full or half is drawn in its place, and PostEffects keeps its own for when this is postEffects again.
    pub aoResolution: AoResolutionSetting,
    /// PostEffects.ssrSteps times this (within the 4 to 128 steps the pass takes): 2 is 128 steps for the default 64, finer contact with thin and distant reflected surfaces at a higher GPU time. PostEffects keeps its steps.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(32)]
    pub ssrStepScale: f32,
    /// The volumetric fog's samples along each view ray times this: the froxel grid's 64 slices deep (8 to 256), its froxels across and down finer by the scale's square root (12 frame pixels a froxel at 1, 17 at 0.5, 10 from 2; the grid follows the frame's size), or the raymarch's 24 steps per pixel (4 to 96) where the renderer draws one (RenderCapabilities.volumetricFog). Changing it makes the grid again at the next frame.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub volumetricStepScale: f32,
    /// Samples per pixel where the antialiasing multisamples (msaa4): 4, or 1, which draws FXAA instead. RenderCapabilities.maxMsaaSamples caps it: 1 where the device resolved no MSAA, which draws one sample whatever this says. Changing it remakes the multisampled targets and pipelines next frame.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(4)]
    pub msaaSamples: u32,
    /// Under TAA, the temporal resolve from the render scale (DisplaySettings.renderScale) to the output: auto (the default and medium: fsr3 below scale 1, taau at it), taau (low) or fsr3 (high). A device lacking fsr3 (RenderCapabilities.upscalers) draws taau. Switching restarts the history.
    #[og::default(auto)]
    pub upscaler: Upscaler,
    /// The most samples a material map's anisotropic filter takes (1 to 16; 1 is trilinear): fewer blur a surface seen at a grazing angle sooner, for less texture bandwidth. Low sets 4, medium 8, high and the default 16. A device that filters no anisotropy (a software rasterizer) takes 1 whatever this says. The materials take a change over the next frames, a few in each.
    #[og::default(16)]
    #[og::min(1)]
    #[og::max(16)]
    pub maxAnisotropy: u32,
    /// og.Clouds' samples along each view ray through a layer times this: 48 at 1 (8 to 256), the rain shafts' 12 (6 to 32), and towards the sun from each: 5 at 1 (2 to 6). Low sets 0.5 (3 towards the sun), medium 0.75, high 1.5 (6). More is smoother in thin and far cloud and shades each billow by the next more finely, at a higher GPU time.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(5)]
    pub cloudStepScale: f32,
    /// At most this many of og.Clouds' volumetric layers are drawn (1 or 2): the low one kept, else the middle one; the high sheet is always drawn. Low sets 1.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(2)]
    pub cloudLayers: u32,
    /// og.Clouds' fine work: the detail in the light near the eye, more of it towards a low sun, the cloud map read smoothly near the eye, the cirrus' finest fibres. Low disables it.
    #[og::default(true)]
    pub cloudDetail: bool,
    /// The frame's pixels each texel of og.Clouds' march spans each way (2 to 4): the clouds are marched at the frame's size over this, a quarter of the texels each frame with the rest carried from the frames before, and drawn up from there. Low sets 4 (a quarter of 2's texels, softer cloud edges); medium 3; high and the default 2.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(4)]
    pub cloudTexel: u32,
    /// og.Sky's air between the camera and the scene (its aerial perspective) times this: the volume it is drawn from 32 slices deep at 1 (8 to 128), and where no volume is drawn (planar reflections, reflection probes, views, and devices without compute or the depth prepass, RenderCapabilities) the most samples along each pixel's ray, 6 at 1 (2 to 16). Low sets 0.5, high 2. More draws the air's light finer in depth and towards the sun at a higher GPU time; fewer may band it on far slopes.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub airStepScale: f32,
    /// What the terrain's shading spends near the eye (past where a pixel spans a tile's texel it reads its baked far albedo whatever this says): high (the default and high preset) hex-tiles each layer whole, lays the macro relief's six sizes (96 to 3 m) and reads the layers' detail normals; medium (the medium preset) blends the hex tiles only along their seams, three relief sizes (96 to 24 m), no detail normals; low (the low preset) reads each layer once, no macro relief, and reads a terrain stamp's sky in half the directions.
    #[og::default(high)]
    pub terrainQuality: TerrainQualitySetting,
    /// What the water spends (og.Water). Every row draws the same water, a lower one on coarser grids. medium (the default and the medium preset): the surface's clipmap of 9 levels of 80 cells, three FFT cascades of 128 texels with the coarsest displacing the surface, two foam field levels of 256, the caustics' grid, a 128 disturbance grid, the falls' spray at half with the mist alone carrying it on falls under 32 pixels across. low (the low preset): 8 levels of 64 cells, two cascades of 64 that only shade, one foam level of 128, no caustics' grid and no disturbance grid (the contact foam stays), the falls' mist without spray. high (the high preset): 10 levels of 128 cells, three cascades of 256 with two displacing, two foam levels of 512, a 256 disturbance grid, the refraction blurred by depth and roughness, the full spray, and the scene mirrored in the largest calm body in view (og.Water.reflection auto).
    pub waterQuality: GraphicsQuality,
    /// What the ground cover spends (og.GroundCover): where blades are drawn one by one, where strips and then the ground's colour take over, how small on screen a copy shrinks before the ground's colour takes it, and which shadows it casts. Every row draws the same cover to the horizon, a lower one coarser and nearer. medium (the default and the medium preset): blades at half density to 64 m with five segments, strips from 32 m, copies down to 3 px, blades and small copies in the first cascade, trees in all and their impostors with parallax. low (the low preset): blades at a quarter density to 40 m with three segments, strips from 20 m, copies down to 6 px, no blade or small-copy shadows, trees in two cascades, flat impostors. high (the high preset): blades at full density to 160 m with seven segments, strips from 80 m, copies down to 2 px, blades in two cascades and small copies in one, impostors marched from below, trees in planar reflections.
    pub vegetationQuality: GraphicsQuality,
    /// What the sky spends (og.Sky and what is drawn in it). Every row draws the same sky, a lower one more coarsely, but for the shafts the clouds cast through the air seen against the sky, which low leaves out (the air in front of the scene keeps them at every row). medium (the default and the medium preset): og.Aurora's curtains followed by 384 points each and their sheets read at 4 samples where a view ray crosses them; the shafts at 6 samples along a ray under the clouds. low (the low preset): 192 points, 2 samples, the curtains moved every other frame; no shafts against the sky. high (the high preset): 768 points, 8 samples; the shafts at 10.
    pub skyQuality: GraphicsQuality,
    /// What particles, trails and effect meshes spend, which is the pixels they cover. medium (the default and the medium preset): large glowing billboards at half resolution, a medium (smoke, dust) lit through two shadow lookups across each puff with the probe GI, distortion drawn. low (the low preset): every large billboard at half resolution (composited after the other blended surfaces), a medium lit through one shadow lookup and the sky's light without the GI, no distortion. high (the high preset): fewer billboards at half resolution (only those spanning a larger share of the view).
    pub effectsQuality: GraphicsQuality,
    #[og::group("Interpolation")]
    /// Draw what moves between the last two ticks: a frame between ticks blends entities, og.Camera and skinned joints from the tick before the last to the last, showing the world up to one tick late. Frames on a tick boundary, screenshots and captures draw the last tick. Presentation only.
    #[og::default(true)]
    pub interpolate: bool,
    /// An entity or og.Camera that moved further than this between the last two ticks is drawn at the last tick, not blended: a teleport or a respawn this far needs no og.render.snap. og.Camera's is a cut: what it comes to is drawn whole, without fading in. 0 never snaps by distance.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub snapDistance: f32,
}

/// How the renderer draws this entity between ticks while RenderSettings.interpolate is on; an entity without it is blended. Presentation only: the renderer reads it, the simulation never does.
#[og::component]
pub struct Interpolation {
    /// Draw this entity, and everything under it through og.Parent, at the last tick's transform on every frame, never blended: a marker the game already moves every frame, or an object that jumps on purpose (a clock hand that ticks).
    pub off: bool,
}

/// Draw entity, and everything under it through og.Parent, at its tick transform on the frames until the next tick instead of blending from where it was (RenderSettings.interpolate): call it on the tick a game teleports, respawns or resets an entity, so it does not glide across the screen. Hair on it (og.groom.step) goes along instead of being left behind. A move past RenderSettings.snapDistance snaps without it. Systems and commands may call it; it is presentation only and never reaches the world, world_hash or a snapshot.
#[og::returns("Refused for a dead entity.")]
pub fn snap(
    /// The world whose renderer draws it.
    world: World,
    /// The entity that was moved.
    entity: Entity,
) -> Result<Void> {
}

/// Draw og.Camera at its tick pose on the frames until the next tick instead of blending from where it was: a cut. A camera move past RenderSettings.snapDistance snaps without it. Presentation only, as og.render.snap.
pub fn snapCamera(
    /// The world whose renderer draws it.
    world: World,
) {
}

/// Prepare this world's render and compute pipelines, as three.js renderer.compileAsync, a few per frame starting next frame. Covers what the world draws now, regardless of camera direction, with every lit feature, and what the materials, emitters and effect materials it has loaded can draw: an effect loaded before the call spawns without compiling. Content loaded later compiles on first draw. Asynchronous where supported; otherwise runs on the frame's thread. On the web they compile together while the game waits for them, from its first og.loading.stage or og.loading.idle to og.loading.done, and one at a time while it is played. That wait leaves out the variants for the lit features the world does not use yet (a first lamp, decal, rect light, dissolve), which take as long again: they are made after og.loading.done. A feature that turns on before then has its own pipelines made first; until they are, the frames draw everything as before, without that feature. To show one from the first played frame, have the world use it before og.loading.idle answers true. Natively none is left out. After the next frame it also builds the UI's documents on a copy of the UI and physics' height-field chunk shapes, once, so the first played frame does not. Presentation only: nothing a tick reads changes.
#[og::aliases(
    "compileAsync, warm up shaders, prewarm pipelines, shader precompile, PSO precaching, Unity ShaderVariantCollection.WarmUp, Unreal PSO precache"
)]
pub fn compile(
    /// The world whose renderer compiles.
    world: World,
) {
}

/// Set the fade-in of entity's og.Model or light when streaming brings it into view. By default an entity a cell spawned, and a model or HLOD proxy hidden while its textures were prepared, is dithered in over 0.4 s; a light ramps its intensity instead. seconds is the fade's length; 0 draws it whole at once. On a cell (og.StreamCell) it sets everything the cell spawns that has no setting of its own, and the cell's proxies. Presentation only, as og.render.snap: never in the world, world_hash or a snapshot; it lasts while the entity lives.
#[og::returns("Refused for a dead entity, or a negative or non-finite length.")]
pub fn reveal(
    /// The world whose renderer draws it.
    world: World,
    /// The entity with the og.Model or the light, or the cell.
    entity: Entity,
    /// The fade's length in seconds; 0 draws the model whole at once.
    seconds: f32,
) -> Result<Void> {
}
