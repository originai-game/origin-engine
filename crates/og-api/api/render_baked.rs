#![og::part(render)]

/// How the device draws the volumetric fog (RenderCapabilities.volumetricFog).
pub enum VolumetricFog {
    /// A grid of view-aligned cells over the camera's frustum (160 by 90 by 64, slices deepening quadratically) lit in compute by the sun through its cascades and by the clustered lights through their shadows and cookies (eight samples a cell), integrated front to back: what the engine draws with.
    froxel,
    /// Each pixel's view ray marched through the fog in 24 jittered steps, lit by the sun through its cascades and by the first 8 point, spot and rect lights of its screen cluster (RenderCapabilities.volumetricLights), with no compute pass: og-render's alternative to the froxel grid.
    raymarch,
}

/// A rectangle of light, as three.js RectAreaLight: width by height metres centred on the entity in its local xy plane, facing along its local -Z, emitting color * intensity from its front (both faces with twoSided). Shaded with linearly transformed cosines (Heitz et al. 2016). og bake lightmaps traces its exact soft shadows into the bounce light, castShadow or not.
/// Rect lights are clustered with the point and spot lights and share their MAX_LIGHTS budget; each reaches where it would light a white surface facing it at one hundredth of one, fading smoothly to zero there.
#[og::component]
pub struct RectLight {
    /// The light's linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The emitted radiance (luminance), as three.js RectAreaLight.intensity, in the frame's unit of light: 1 is 28 571 cd/m² (a 300 cd/m² panel is 0.01).
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Its size along the entity's local x, as RectAreaLight.width.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// Its size along the entity's local y, as RectAreaLight.height.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// Emit from the back face as well (a hanging panel lit both ways).
    pub twoSided: bool,
    /// Cast a soft shadow: a shadow map from the rectangle's centre (two when twoSided, counted in the shadowed lights' budget) read with percentage-closer soft shadows, sharp at contact and widening with the rectangle's size away from it.
    pub castShadow: bool,
    /// How the light may change while the game runs: what og bake lightmaps bakes of it and what is drawn every frame (stationary, the default; movable; static).
    #[og::default(stationary)]
    pub mobility: LightMobility,
}

/// A box of irradiance probes: every surface drawn inside it without a lightmap takes its ambient light (the sky's, bounced by the scene and occluded by it) from the probes, over GlobalIllumination's probes round the camera and the sky's light, fading out one probe spacing past the box's faces. The smallest box holding a point wins.
/// The box is the og.Volume on its entity, as the world's axes bound it; without one it has no box and nothing is baked or drawn. og bake lightmaps traces the light arriving at a grid of points spacing metres apart inside it, whatever its update; unbaked, a baked region lights nothing and og doctor --project names the scene. A box that would take more than 32 probes a side or 4096 in all is given a coarser spacing. Up to eight regions are drawn, the nearest the camera.
#[og::component]
pub struct IrradianceRegion {
    /// The most distance between neighbouring probes.
    #[og::default(1)]
    #[og::min(0.1)]
    #[og::max(16)]
    #[og::unit(m)]
    pub spacing: f32,
    /// Whether its probes keep their bake (baked, the default) or are traced again while the game runs (live).
    #[og::default(baked)]
    pub update: RegionUpdate,
    /// While live: a multiplier on the light its probes take off the surfaces around them; 1 is physical. The sky's light and emissive surfaces' are not scaled.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
}

/// How an IrradianceRegion's probes follow the game.
pub enum RegionUpdate {
    /// As og bake lightmaps traced them: the static scene's light, drawn on every device.
    baked,
    /// Traced again while the game runs, as GlobalIllumination's probes are (a share of them each frame when the live regions hold more than 2048 probes): they follow moving lights, doors and the sun, gaining a bounce each frame, and shiny surfaces inside see their occlusion of the sky. Where nothing is traced (GlobalIllumination.allowed false, or a device without compute shaders: WebGL2) the region draws its bake.
    live,
}

/// A RegionUpdate field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = RegionUpdate)]
pub struct RegionUpdate;

/// One instantiated scene's baked lighting, as og.render.bakedLighting reports it.
pub struct BakedScene {
    /// The scene's canonical content id, such as `base/scenes/cornell`.
    pub scene: String,
    /// Its lightmap and probes are loaded and drawn.
    pub baked: bool,
    /// Why not, when not: the scene has no bake (`og bake lightmaps` writes a checked file.lightmap declaration and binary pages), its bake is stale (a static model or the scene changed since; the reason names which), or RenderSettings.bakedLighting is off. Empty when baked.
    pub reason: String,
    /// Static model instances drawn with the lightmap.
    pub models: u32,
    /// Lightmap pages (RGBA16F texture array layers).
    pub pages: u32,
    /// The pages' side in texels.
    pub texels: u32,
    /// Baked IrradianceRegion grids its dynamic objects sample.
    pub volumes: u32,
    /// Probes in those grids.
    pub probes: u32,
}

/// The baked lighting of every scene instantiated in the world, in instantiation order: whether it is drawn, and why not. A scene with no static model and no IrradianceRegion is not listed.
pub fn bakedLighting(
    /// The world asked.
    world: World,
) -> List<BakedScene> {
}
