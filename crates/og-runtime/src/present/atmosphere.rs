//! The E5 round's rendering from the world (`og.atmosphere` and the
//! drawing of the physics that has a look): og.Fog, og.Sky's clouds and
//! aurora and og.Weather into the scene's fog, sky and particles; og.Water
//! and its form (with an og.WaterSurface's heights), og.Water2D over an og.WaterLine,
//! og.Fluid2D as metaballs (a group as one surface), og.Fluid3D as a
//! screen-space surface (a group's particles coloured by their mix), visible og.Rope and
//! og.Cloth; and the material shaders (`og.load.shader`, `og.render.shaderMaterial`,
//! `og.render.setShaderParam`), a module each under `atmosphere/`. Like the rest of extraction it reads the
//! world (and the physics' last step) and never writes either.

mod fluid;
mod shader;
mod sky;
mod soft;
mod water;
mod weather;

pub(crate) use shader::load_shader;
pub use shader::{
    og_load_shader, og_render_set_material_shader, og_render_set_shader_param,
    og_render_shader_material,
};
#[cfg(not(feature = "publish"))]
pub(crate) use sky::derive;
pub use sky::og_atmosphere_time_of_day;
pub(crate) use sky::{day_night_sun, sky_of};

use crate::host::codec::Layout;
use crate::host::wire::{Color, record};
use crate::present::extract::{Hierarchy, RenderState};
use glam::Vec3;
use og_core::IdMap;
use og_ecs::World;
use og_render::{MaterialHandle, MeshHandle};
use std::collections::BTreeMap;

/// The layouts of the records this module reads, and the physics whose
/// last step it draws.
#[derive(Default)]
pub(crate) struct AtmoLayouts {
    fog: Option<Layout>,
    fog_volume: Option<Layout>,
    volume: Option<Layout>,
    sky: Option<Layout>,
    clouds: Option<Layout>,
    cloud_form: Option<Layout>,
    cirrus_form: Option<Layout>,
    aurora: Option<Layout>,
    day_night: Option<Layout>,
    season: Option<Layout>,
    weather_form: Option<Layout>,
    weather_state: Option<Layout>,
    /// The air everything moves in, og.Weather's with it.
    air: crate::bind::wind::AirLayouts,
    water: crate::bind::water::WaterLayouts,
    water_2d: Option<Layout>,
    water_line: Option<Layout>,
    fluid: Option<Layout>,
    fluid3d: Option<Layout>,
    rope: Option<Layout>,
    cloth: Option<Layout>,
    soft: Option<Layout>,
    garment: Option<Layout>,
    pub ragdoll: Option<Layout>,
    pub physics: Option<og_physics::PhysicsSystem>,
}

impl AtmoLayouts {
    /// The records the key light reads (`crate::present::key_light`).
    pub(crate) fn day_night(&self) -> Option<&Layout> {
        self.day_night.as_ref()
    }

    pub(crate) fn sky(&self) -> Option<&Layout> {
        self.sky.as_ref()
    }

    pub(crate) fn season(&self) -> Option<&Layout> {
        self.season.as_ref()
    }

    /// The air a frame draws: og.Wind, its gusts and the og.WindMotors where
    /// the tick or the interpolated frame places them (`wind::frame_air`).
    pub(crate) fn air(
        &self,
        world: &World,
        matrix: impl FnMut(u64) -> glam::Mat4,
    ) -> og_env::air::Air {
        crate::bind::wind::frame_air(world, &self.air, matrix).2
    }

    pub fn from(
        get: impl Fn(&str) -> Option<Layout>,
        physics: Option<og_physics::PhysicsSystem>,
    ) -> AtmoLayouts {
        AtmoLayouts {
            fog: get("og.Fog"),
            fog_volume: get("og.FogVolume"),
            volume: get("og.Volume"),
            sky: get("og.Sky"),
            clouds: get("og.Clouds"),
            cloud_form: get(crate::bind::forms::CLOUD),
            cirrus_form: get(crate::bind::forms::CIRRUS),
            aurora: get("og.Aurora"),
            day_night: get("og.DayNight"),
            season: get(crate::bind::season::STATE),
            weather_form: get(crate::bind::forms::WEATHER),
            weather_state: get("og.WeatherState"),
            air: crate::bind::wind::AirLayouts::from(&get),
            water: crate::bind::water::WaterLayouts::from(&get),
            water_2d: get("og.Water2D"),
            water_line: get("og.WaterLine"),
            fluid: get("og.Fluid2D"),
            fluid3d: get("og.Fluid3D"),
            rope: get("og.Rope"),
            cloth: get("og.Cloth"),
            soft: get("og.SoftBody"),
            garment: get("og.Garment"),
            ragdoll: get("og.Ragdoll"),
            physics,
        }
    }
}

/// Whether the picture needs a frame every tick, not one now and then that
/// catches up: the renderer simulates a body of the world, whose steps take
/// the air, the pins and the solids of the frame they are drawn in, or
/// something throws water, by where the frame finds it.
pub(crate) fn each_tick(world: &World, l: &AtmoLayouts) -> bool {
    l.physics.as_ref().is_some_and(|p| p.water_thrown()) || soft::any_visual(world, l)
}

/// What this module keeps between frames: the weather's emitters by weather, the
/// cloths' meshes, the loaded shaders and the shader materials.
#[derive(Default)]
pub(crate) struct AtmoState {
    weather: Vec<(u64, og_render::ParticleEmitter, og_render::EmitterHandle)>,
    lies: weather::Lies,
    cloths: IdMap<u64, MeshHandle>,
    cloth_material: Option<MaterialHandle>,
    softs: IdMap<u64, MeshHandle>,
    soft_material: Option<MaterialHandle>,
    /// Which of the rivers' falls are fluids.
    falls: og_render::FallFluids,
    /// `og.load.shader` handles by load index, and loads by path.
    pub shaders: Vec<og_render::ShaderHandle>,
    pub shader_paths: BTreeMap<String, usize>,
    /// Ragdoll rigs by entity (`og.physics.setRagdollRig`), replayed into
    /// a reloaded world's physics, and this frame's palette of each posed
    /// model by entity.
    pub rigs: IdMap<u64, crate::bind::physics_ext::KeptRig>,
    pub palettes: IdMap<u64, u32>,
}

/// og.Fog, og.Sky, og.DayNight, og.Weather, og.Wind, og.Water (and its form), og.Water2D,
/// og.Fluid2D, og.Fluid3D, og.Rope and og.Cloth into `rs.scene`. Returns the keys of
/// the instances it added (cloth), for per-object motion.
pub(crate) fn extract(world: &World, rs: &mut RenderState, h: &mut Hierarchy) -> Vec<(u64, u32)> {
    let RenderState {
        scene,
        draw,
        atmo,
        notes,
        fx,
        opening,
        loading,
        backend,
        interp,
        ..
    } = rs;
    let layouts = &draw.atmo;
    let world_wind = crate::bind::wind::extract(world, scene, &layouts.air, h);
    sky::extract(world, scene, layouts, world_wind, fx);
    let host = weather::Host {
        lifelike: fx.lifelike,
        // (The frame before the first tick is drawn before a host asks
        // whether to lift its screen.)
        loads: *loading && !scene.frame.waiting || opening.covered() || world.time().tick == 0,
        lacks: (backend.as_ref().filter(|_| interp.display))
            .map(|b| b.frame_stats().weather_lacks)
            .unwrap_or_default(),
    };
    weather::extract(world, scene, layouts, atmo, world_wind, host);
    fog_volumes(world, scene, layouts, h, notes);

    // Ragdolls blended into their models' palettes, interpolated across display frames.
    crate::bind::physics_ext::draw_ragdolls(world, rs, &mut |e| (h.world_of(e), h.blend_alpha(e)));
    water::extract(world, rs, h);
    fluid::extract(world, rs, h);
    soft::extract(world, rs)
}

/// og.FogVolume into `scene`: each at its entity's pose with the og.Volume
/// beside it, in entity order. One scaled without an og.Volume is noted:
/// it fills the world, and the scale its author gave it bounds nothing.
fn fog_volumes(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AtmoLayouts,
    h: &mut Hierarchy,
    notes: &mut Vec<String>,
) {
    #[cfg(feature = "publish")]
    let _ = &notes;
    scene.atmosphere.fog_volumes =
        crate::present::fx::read_rows::<record::FogVolume>(world, layouts.fog_volume.as_ref())
            .into_iter()
            .map(|(e, v)| {
                let (scale, quaternion, position) = h.world_of(e).to_scale_rotation_translation();
                let volume = crate::world::region::volume_of(
                    world,
                    layouts.volume.as_ref(),
                    og_ecs::Entity::from_bits(e),
                );
                #[cfg(not(feature = "publish"))]
                if volume.is_none() && (scale - glam::Vec3::ONE).abs().max_element() > 1e-3 {
                    notes.push(format!(
                        "og.FogVolume on {} has no og.Volume, so its fog fills the world: its og.Transform.scale {scale} bounds nothing; add og.Volume to the entity to keep the fog inside that box",
                        og_ecs::Entity::from_bits(e),
                    ));
                }
                og_render::FogVolume {
                    at: og_env::volume::Placement {
                        position,
                        quaternion,
                        scale,
                    },
                    volume,
                    color: rgb(&v.color),
                    density: v.density,
                    scattering: v.scattering,
                }
            })
            .collect();
}

fn rgb(c: &Color) -> Vec3 {
    Vec3::new(c.r, c.g, c.b)
}
