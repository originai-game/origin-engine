//! What a frame may cost ([`RenderQuality`], `RenderScene::quality`): the
//! switches and sizes the renderer reads every frame on top of what the
//! scene asks for, and the graphics presets ([`QualityPreset`]) that set
//! them. The API's RenderSettings carries the same fields one to one
//! (`og.render.applyQuality` writes a preset's row of them), so what the
//! renderer reads is what the world holds: no preset state lies behind
//! the fields.
//!
//! The default is the full frame: every effect the scene asks for at the
//! settings it asks for, the shadow maps at the size the renderer was
//! made with, MSAA at [`crate::MSAA_SAMPLES`]. Each switch only takes
//! away, each scale only scales what the scene asks for: a scene that
//! asks for no screen-space reflections draws none whatever
//! [`RenderQuality::ssr_step_scale`] says.

use crate::AoResolution;
use crate::shadows::{DEFAULT_SHADOWED_LIGHTS, MAX_SHADOWED_LIGHTS};
use crate::volumetric::{FROXEL_SLICES, RAYMARCH_STEPS};

/// How lit surfaces filter their lights' shadows (shadow_filter.wgsl).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShadowFilter {
    /// One bilinear comparison: a texel's edge.
    Hard,
    /// Castaño's 3x3 tent (four comparisons): the same soft edge at any
    /// distance from the caster.
    #[default]
    Soft,
    /// Contact hardening: the blockers in depth bands, each band's shadow
    /// spread over the penumbra its distance and the light's size give
    /// (sharp at contact, wide far behind). The compatibility tier draws
    /// [`Self::Soft`].
    Layered,
}

/// The run-time quality of a frame (`RenderScene::quality`; the API's
/// RenderSettings quality fields). Changing [`Self::shadow_map_scale`],
/// [`Self::msaa_samples`] or the froxel grid's depth
/// ([`Self::volumetric_step_scale`]) remakes the shadow maps, the
/// multisampled targets and pipelines or the froxel volumes at the next
/// frame; the switches and the other scales cost nothing to change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderQuality {
    /// Spread live sky capture and filtering over 13 frames (low preset).
    /// False keeps environment light and reflections on the current frame;
    /// slicing trades lighting latency for lower peak GPU cost.
    pub sky_capture_sliced: bool,
    /// How lit surfaces filter shadows ([`ShadowFilter`]).
    pub shadow_filter: ShadowFilter,
    /// Allow HDR bloom. Low skips its pyramid without changing the
    /// scene's bloom settings; authored 2D glow remains independent.
    pub bloom: bool,
    /// At most this many point, spot and rect lights cast shadows in a
    /// frame, the brightest at the camera kept; the renderer's
    /// [`crate::RenderInfo::shadowed_lights`] caps it (0: none).
    pub shadowed_lights: u32,
    /// The directional light's cascades, 1 to [`crate::MAX_CASCADES`]
    /// ([`crate::RenderInfo::shadow_cascades`] caps it): more cover the
    /// same shadow distance with finer near shadows, one cascade pass and
    /// one map of [`crate::RenderDesc::shadow_map_size`] each. Changing it
    /// remakes the cascade array at the next frame. 3 by default.
    pub shadow_cascades: u32,
    /// Refresh the moving shadows of one stable cascade each frame; new
    /// views and changes to static casters always redraw immediately.
    pub shadow_cascades_sliced: bool,
    /// The shadow atlas at this fraction of its full side
    /// ([`crate::RenderDesc::shadow_map_size`], the cascades'; a local
    /// light's tile is a quarter of it), within 64 texels, the device's and
    /// 4096. Changing it makes the atlas again at the next frame.
    pub shadow_map_scale: f32,
    /// The sun's far static shadow: past the cascades, out to
    /// [`crate::shadow_fit::FAR_REACH`] round the camera, the static
    /// casters (not the terrain, which its horizon map shades) in a square
    /// half the atlas's side (1024 texels at the default scale, 2048 at
    /// the high preset's), drawn again only when the camera crosses one of
    /// its cells or a static caster in it changes. Changing it makes the
    /// atlas again at the next frame.
    pub far_shadows: bool,
    /// The fog (`RenderScene::fog`) and the fog volumes are drawn by the
    /// volume (`volumetric.rs`: shafts, the local lights); false lights the
    /// same medium in closed form (the sun unshadowed and the sky) and
    /// draws no fog volumes. Under water false takes the shafts alone: the
    /// local lights' glow in the water is drawn at every quality.
    pub volumetric_fog: bool,
    /// Particles fade against the scene behind them (their emitter's
    /// `soft_distance`, else half of each billboard's radius); false draws
    /// them hard-edged (and asks no depth prepass for them).
    pub soft_particles: bool,
    /// Every particle system's emission times this (0..1), each emitter
    /// kept above it where it would otherwise have only a few particles
    /// alive ([`crate::ParticleEmitter::thinned`]): fewer particles drawn,
    /// and fewer pixels blended where an effect has many. Drawing only:
    /// the tick's particle events and collisions are the full emitter's.
    pub particle_emission: f32,
    /// At most this many composed effects (the API's og.Vfx) drawn at once,
    /// and at most this many particle slots among their emitters: past
    /// either, extraction leaves out the oldest one-shot effects, then the
    /// oldest looping ones. Drawing only: their events, shakes and sounds
    /// are the tick's. The renderer draws whatever it is given; extraction
    /// reads these.
    pub max_vfx: u32,
    pub max_vfx_particles: u32,
    /// `PostEffects::ssr` draws; false leaves smooth surfaces the
    /// reflection probes' and the environment's reflection.
    pub ssr: bool,
    /// The reflection probes a frame draws, each a layer of the reflection
    /// atlas (reflection_atlas.rs): the first of the scene's, within the
    /// tier's (16 full, 8 compatibility and mini-game, 4 GL); the rest are
    /// not drawn.
    pub reflection_layers: u32,
    /// The reflection atlas's side (32 to 1024, a power of two): the
    /// environment's and every probe's reflection, mirror-sharp at it.
    /// Changing it or [`Self::reflection_layers`] makes the atlas again at
    /// the next frame, and with it the probes' captures.
    pub reflection_size: u32,
    /// Screen-space contact shadows for shadowed point and spot lights.
    pub contact_shadows: bool,
    /// Reflection ray resolution; `None` keeps the scene's choice.
    pub ssr_resolution: Option<AoResolution>,
    /// `PostEffects::ao` darkens creases; false draws none.
    pub ambient_occlusion: bool,
    /// The irradiance field's probes are traced (`PostEffects::gi` and the
    /// live regions, field.rs); false draws the baked regions alone.
    pub global_illumination: bool,
    /// The screen's near-field bounce over the field (ssgi.rs) draws.
    pub ssgi: bool,
    /// The probe GI's cascades (1 to 4), each doubling the reach of the
    /// one before.
    pub gi_cascades: u32,
    /// The rays a probe casts each time it is relit (32 to 256).
    pub gi_rays: u32,
    /// The resolution `PostEffects::ao` (and `PostEffects::gi`) is searched at: `None` (the
    /// default) is the scene's [`crate::AmbientOcclusion::resolution`];
    /// `Some` replaces it, the scene's kept for when it is `None` again.
    pub ao_resolution: Option<AoResolution>,
    /// `PostEffects::ssr`'s steps along each ray times this (within the
    /// 4 to 128 the pass takes): 2 is 128 steps for the default 64, finer
    /// contact with thin and distant reflected surfaces.
    pub ssr_step_scale: f32,
    /// Volumetric fog's samples along each view ray times this: the
    /// froxel grid's [`FROXEL_SLICES`] slices deep (each sliced more thinly,
    /// so a shaft's edge in depth and the fog in front of a near surface
    /// resolve more finely), or the raymarch's [`RAYMARCH_STEPS`] steps
    /// ([`crate::VolumetricMethod::Raymarch`]); within 8 to 256 slices and 4 to
    /// 96 steps. The froxels across and down follow its square root
    /// ([`crate::volumetric::froxel_tile`]: the frame's pixels a froxel spans).
    pub volumetric_step_scale: f32,
    /// Samples per pixel where antialiasing multisamples
    /// ([`crate::Antialias::Msaa4`]):
    /// [`crate::MSAA_SAMPLES`], or 1, which draws FXAA instead
    /// ([`crate::RenderInfo::antialias`] says which is drawn).
    /// [`crate::RenderInfo::msaa_samples`] caps it, as
    /// [`crate::RenderInfo::shadowed_lights`] caps
    /// [`Self::shadowed_lights`]: where the device did not resolve MSAA
    /// (TAA, FXAA, none, or FXAA for want of a multisampled HDR format)
    /// it is 1, and one sample is drawn whatever this says.
    pub msaa_samples: u32,
    /// The temporal resolve under TAA ([`crate::Upscaler`]): FSR 3.1 below
    /// render scale 1 and TAAU at it (`Auto`: the default and medium), TAAU
    /// alone (low) or FSR 3.1 alone (high), which is sharper and steadier
    /// in motion at more GPU time.
    pub upscaler: crate::Upscaler,
    /// The most samples a material map's anisotropic filter takes (1 to
    /// 16; 1: trilinear): fewer blur a surface seen at a grazing angle
    /// sooner, for less texture bandwidth.
    /// [`crate::RenderInfo::sprite_anisotropy`] caps it. Changing it makes
    /// the materials' groups again at the next frame. 16 by default.
    pub max_anisotropy: u32,
    /// The clouds' samples along each view ray through a layer times this
    /// (48 at 1, within 8 to 256; the rain shafts' 12 within 6 to 32), and
    /// towards the sun from each (5 at 1, within 2 to 6).
    pub cloud_step_scale: f32,
    /// At most this many of the clouds' volumetric layers are marched (1
    /// or 2): the low one kept, else the middle one; the high sheet is
    /// always drawn.
    pub cloud_layers: u32,
    /// The clouds' fine work: the detail in the light's near samples, more
    /// samples towards a low sun, the map read between its texels near the
    /// eye, the cirrus' finest fibres. False draws them without.
    pub cloud_detail: bool,
    /// The frame's pixels a texel of the clouds' march spans each way (2
    /// to 4): the main camera's clouds are marched at the frame's size
    /// over this, one texel of each two by two a frame, and drawn up from
    /// there. 4 marches a quarter of 2's texels.
    pub cloud_texel: u32,
    /// The physical sky's air between the eye and the scene (aerial.rs):
    /// the volume's slices deep (32 at 1, within 8 to 128) and the most
    /// samples a surface's own march takes where the volume is not drawn
    /// (6 at 1, within 2 to 16), times this. Changing the slices makes the
    /// volume again at the next frame.
    pub air_step_scale: f32,
    /// What the terrain's shading spends ([`TerrainQuality`]).
    pub terrain: TerrainQuality,
    /// What the water spends, a preset's row of its own table
    /// (`systems/water/quality.rs`): its clipmap's and its
    /// waves' grids, its foam field, its caustics, its disturbance, the
    /// refraction's blur and the planar reflection it picks by itself.
    /// Medium by default.
    pub water: QualityPreset,
    /// What the ground cover spends, a preset's row of its own table
    /// ([`crate::VegetationBudget`]): how dense and how far its blades
    /// are drawn one by one, where strips take over, how small on screen
    /// a copy shrinks before the ground's colour takes it, which cascades
    /// it casts into, the cover field's size and the impostors' parallax.
    /// Medium by default.
    pub vegetation: QualityPreset,
    /// What the sky spends, a preset's row of its subsystems' own tables:
    /// the aurora's curves and the samples across each curtain a ray
    /// crosses, made again every frame or every other
    /// (`media/aurora.rs` `AuroraBudget`). Medium by default.
    pub sky: QualityPreset,
    /// What particles, strips and effect meshes spend, where their cost is:
    /// the pixels they cover (`particles/budget.rs` `FxBudget`): which
    /// large billboards draw at half resolution, how a medium is lit,
    /// whether distortion draws. Medium by default.
    pub effects: QualityPreset,
}

/// What the terrain's shading may cost (`RenderQuality::terrain`, the
/// API's RenderSettings.terrainQuality), cheapest first. Past where a
/// pixel spans a tile's texel the ground reads its baked far albedo
/// whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum TerrainQuality {
    /// One read per projection (no hex-tiling), no macro relief, no
    /// detail normals; a stamp's sky read in four azimuths of three steps.
    Low,
    /// Hex-tiling pruned to the hexagons' seams (most of each hexagon one
    /// read), the macro relief's three coarsest octaves (96 to 24 m), no
    /// detail normals; a stamp's sky in eight azimuths of six steps.
    Medium,
    /// Whole hex-tiling, the macro relief's six octaves (96 to 3 m) and
    /// the layers' detail normals.
    #[default]
    High,
}

impl TerrainQuality {
    /// `TerrainUniform.quality` (terrain.wgsl): the hex-tiling (0 none, 1
    /// pruned, 2 whole), the macro relief's octaves, 1 with detail normals,
    /// a stamp's sky's azimuths.
    pub(crate) fn uniform(self) -> [f32; 4] {
        match self {
            TerrainQuality::Low => [0.0, 0.0, 0.0, 4.0],
            TerrainQuality::Medium => [1.0, 3.0, 0.0, 8.0],
            TerrainQuality::High => [2.0, 6.0, 1.0, 8.0],
        }
    }
}

impl Default for RenderQuality {
    fn default() -> Self {
        RenderQuality {
            sky_capture_sliced: false,
            shadow_filter: ShadowFilter::Soft,
            bloom: true,
            shadowed_lights: DEFAULT_SHADOWED_LIGHTS as u32,
            shadow_cascades: 3,
            shadow_cascades_sliced: false,
            shadow_map_scale: 1.0,
            far_shadows: true,
            volumetric_fog: true,
            soft_particles: true,
            particle_emission: 1.0,
            max_vfx: 64,
            max_vfx_particles: 65_536,
            ssr: true,
            reflection_layers: 8,
            reflection_size: 128,
            contact_shadows: true,
            ssr_resolution: None,
            ambient_occlusion: true,
            global_illumination: true,
            ssgi: false,
            gi_cascades: 3,
            gi_rays: 64,
            ao_resolution: None,
            ssr_step_scale: 1.0,
            volumetric_step_scale: 1.0,
            msaa_samples: crate::MSAA_SAMPLES,
            upscaler: crate::Upscaler::Auto,
            max_anisotropy: 16,
            cloud_step_scale: 1.0,
            cloud_layers: 2,
            cloud_detail: true,
            cloud_texel: 2,
            air_step_scale: 1.0,
            terrain: TerrainQuality::High,
            water: QualityPreset::Medium,
            vegetation: QualityPreset::Medium,
            effects: QualityPreset::Medium,
            sky: QualityPreset::Medium,
        }
    }
}

/// A graphics preset: a row of [`RenderQuality`] (the API's
/// GraphicsQuality, `og.render.applyQuality`), cheapest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum QualityPreset {
    /// The cheapest frame: hard shadow edges, the probe GI in one cascade
    /// of 32 rays without its screen-space part, four reflection probes at
    /// 128 texels, two shadowed lights, two cascades, half-size shadow
    /// maps and no far shadow, plain fog, hard particles at
    /// half their emission, half the composed effects, no HDR bloom,
    /// screen-space reflections or ambient occlusion, one sample per pixel,
    /// 4× anisotropic filtering, the clouds at half their steps with one
    /// volumetric layer and none of their fine work, marched at a quarter
    /// of the frame's size each way, the air in half its
    /// slices and samples, the terrain's and the water's low shading, the sky's low row; and, for a
    /// game that turns one of those back on, ambient occlusion at half
    /// resolution and half the reflection and fog steps.
    Low,
    /// The full frame with medium terrain shading, half-size shadow maps
    /// and clouds marched at one third of the frame's size each way.
    Medium,
    /// The full frame refined: contact-hardening shadows, the probe GI in
    /// four cascades of 96 rays, sixteen reflection probes at 256 texels,
    /// four cascades, every shadowed light the
    /// renderer allows ([`MAX_SHADOWED_LIGHTS`]), the shadow maps (and so
    /// the far shadow) at twice their side, FSR 3.1 for the temporal resolve,
    /// ambient occlusion and the near-field bounce at the scene's own
    /// resolution, twice the screen-space reflection steps, twice the volumetric
    /// fog's slices, twice the composed effects, half again the clouds'
    /// steps, twice the air's slices and samples and the water's and the sky's high rows.
    High,
}

impl RenderQuality {
    /// The preset's row.
    pub fn preset(preset: QualityPreset) -> RenderQuality {
        match preset {
            QualityPreset::Low => RenderQuality {
                sky_capture_sliced: true,
                shadow_filter: ShadowFilter::Hard,
                bloom: false,
                shadowed_lights: 2,
                shadow_cascades: 2,
                shadow_cascades_sliced: true,
                shadow_map_scale: 0.5,
                far_shadows: false,
                volumetric_fog: false,
                soft_particles: false,
                particle_emission: 0.5,
                max_vfx: 32,
                max_vfx_particles: 32_768,
                ssr: false,
                reflection_layers: 4,
                reflection_size: 128,
                contact_shadows: false,
                ssr_resolution: Some(AoResolution::Half),
                ambient_occlusion: false,
                global_illumination: true,
                ssgi: false,
                gi_cascades: 1,
                gi_rays: 32,
                ao_resolution: Some(AoResolution::Half),
                ssr_step_scale: 0.5,
                volumetric_step_scale: 0.5,
                msaa_samples: 1,
                upscaler: crate::Upscaler::Taau,
                max_anisotropy: 4,
                cloud_step_scale: 0.5,
                cloud_layers: 1,
                cloud_detail: false,
                cloud_texel: 4,
                air_step_scale: 0.5,
                terrain: TerrainQuality::Low,
                water: QualityPreset::Low,
                vegetation: QualityPreset::Low,
                effects: QualityPreset::Low,
                sky: QualityPreset::Low,
            },
            QualityPreset::Medium => RenderQuality {
                terrain: TerrainQuality::Medium,
                shadow_cascades: 2,
                shadow_cascades_sliced: true,
                shadow_map_scale: 0.5,
                cloud_texel: 3,
                cloud_step_scale: 0.75,
                max_anisotropy: 8,
                ..RenderQuality::default()
            },
            QualityPreset::High => RenderQuality {
                shadow_filter: ShadowFilter::Layered,
                ssgi: true,
                gi_cascades: 4,
                gi_rays: 96,
                shadowed_lights: MAX_SHADOWED_LIGHTS as u32,
                shadow_cascades: if og_gpu::vsm_mode() > 0 {
                    crate::MAX_CASCADES
                } else {
                    4
                },
                shadow_map_scale: 2.0,
                reflection_layers: 16,
                reflection_size: 256,
                ssr_resolution: Some(AoResolution::Full),
                ssr_step_scale: 2.0,
                volumetric_step_scale: 2.0,
                max_vfx: 128,
                max_vfx_particles: 131_072,
                upscaler: crate::Upscaler::Fsr3,
                cloud_step_scale: 1.5,
                air_step_scale: 2.0,
                water: QualityPreset::High,
                vegetation: QualityPreset::High,
                effects: QualityPreset::High,
                sky: QualityPreset::High,
                ..RenderQuality::default()
            },
        }
    }

    /// This quality with every field no costlier than `preset`'s row: each
    /// switch on only where both are, each count and scale the smaller,
    /// ambient occlusion at the lower resolution (automatic quality's
    /// preset steps, which cap the game's own quality and never raise it).
    pub fn capped(&self, preset: QualityPreset) -> RenderQuality {
        let row = RenderQuality::preset(preset);
        let ao = |r: Option<AoResolution>| match r {
            Some(AoResolution::Half) => 0,
            None => 1,
            Some(AoResolution::Full) => 2,
        };
        RenderQuality {
            sky_capture_sliced: self.sky_capture_sliced || row.sky_capture_sliced,
            shadow_filter: self.shadow_filter.min(row.shadow_filter),
            bloom: self.bloom && row.bloom,
            shadowed_lights: self.shadowed_lights.min(row.shadowed_lights),
            shadow_cascades: self.shadow_cascades.min(row.shadow_cascades),
            shadow_cascades_sliced: self.shadow_cascades_sliced || row.shadow_cascades_sliced,
            shadow_map_scale: self.shadow_map_scale.min(row.shadow_map_scale),
            far_shadows: self.far_shadows && row.far_shadows,
            volumetric_fog: self.volumetric_fog && row.volumetric_fog,
            soft_particles: self.soft_particles && row.soft_particles,
            particle_emission: self.particle_emission.min(row.particle_emission),
            max_vfx: self.max_vfx.min(row.max_vfx),
            max_vfx_particles: self.max_vfx_particles.min(row.max_vfx_particles),
            ssr: self.ssr && row.ssr,
            reflection_layers: self.reflection_layers.min(row.reflection_layers),
            reflection_size: self.reflection_size.min(row.reflection_size),
            contact_shadows: self.contact_shadows && row.contact_shadows,
            ssr_resolution: if ao(row.ssr_resolution) < ao(self.ssr_resolution) {
                row.ssr_resolution
            } else {
                self.ssr_resolution
            },
            ambient_occlusion: self.ambient_occlusion && row.ambient_occlusion,
            global_illumination: self.global_illumination && row.global_illumination,
            ssgi: self.ssgi && row.ssgi,
            gi_cascades: self.gi_cascades.min(row.gi_cascades),
            gi_rays: self.gi_rays.min(row.gi_rays),
            ao_resolution: if ao(row.ao_resolution) < ao(self.ao_resolution) {
                row.ao_resolution
            } else {
                self.ao_resolution
            },
            ssr_step_scale: self.ssr_step_scale.min(row.ssr_step_scale),
            volumetric_step_scale: self.volumetric_step_scale.min(row.volumetric_step_scale),
            msaa_samples: self.msaa_samples.min(row.msaa_samples),
            upscaler: self.upscaler.capped(preset),
            max_anisotropy: self.max_anisotropy.min(row.max_anisotropy),
            cloud_step_scale: self.cloud_step_scale.min(row.cloud_step_scale),
            cloud_layers: self.cloud_layers.min(row.cloud_layers),
            cloud_detail: self.cloud_detail && row.cloud_detail,
            cloud_texel: self.cloud_texel.max(row.cloud_texel),
            air_step_scale: self.air_step_scale.min(row.air_step_scale),
            terrain: self.terrain.min(row.terrain),
            water: self.water.min(row.water),
            vegetation: self.vegetation.min(row.vegetation),
            effects: self.effects.min(row.effects),
            sky: self.sky.min(row.sky),
        }
    }

    /// The material maps' anisotropic filter's clamp: [`Self::max_anisotropy`]
    /// within 1 to 16, a power of two (a few samplers serve every value),
    /// and within the device's `cap` ([`crate::RenderInfo::sprite_anisotropy`]).
    pub(crate) fn anisotropy(&self, cap: u16) -> u16 {
        let n = self.max_anisotropy.clamp(1, 16) as u16;
        (1u16 << n.ilog2()).min(cap.max(1))
    }

    /// Whether antialiasing that multisamples does (else it is FXAA).
    pub(crate) fn multisample(&self) -> bool {
        self.msaa_samples >= crate::MSAA_SAMPLES
    }

    /// The side of a shadow map of `full` texels at this scale, within 64
    /// and `max`.
    pub(crate) fn shadow_side(&self, full: u32, max: u32) -> u32 {
        scaled(full, self.shadow_map_scale, 8.0).clamp(64, max.max(64))
    }

    /// The steps of screen-space reflections that ask for `steps`.
    pub(crate) fn ssr_steps(&self, steps: u32) -> u32 {
        scaled(steps.clamp(4, 128), self.ssr_step_scale, 32.0).clamp(4, 128)
    }

    /// The froxel grid's slices deep.
    pub(crate) fn froxel_slices(&self) -> u32 {
        scaled(FROXEL_SLICES, self.volumetric_step_scale, 4.0).clamp(8, 256)
    }

    /// The raymarch's steps per pixel.
    pub(crate) fn raymarch_steps(&self) -> u32 {
        scaled(RAYMARCH_STEPS, self.volumetric_step_scale, 4.0).clamp(4, 96)
    }

    /// The air's volume's slices deep (aerial.rs).
    pub(crate) fn air_slices(&self) -> u32 {
        scaled(32, self.air_step_scale, 4.0).clamp(8, 128)
    }

    /// The most samples a surface's own march of the air takes (aerial.wgsl `air_to`).
    pub(crate) fn air_steps(&self) -> u32 {
        scaled(6, self.air_step_scale, 4.0).clamp(2, 16)
    }
}

/// `n` times `scale` (within 0 and `max`; not finite: 1), rounded.
fn scaled(n: u32, scale: f32, max: f32) -> u32 {
    let scale = if scale.is_finite() {
        scale.clamp(0.0, max)
    } else {
        1.0
    };
    (n as f32 * scale).round() as u32
}
