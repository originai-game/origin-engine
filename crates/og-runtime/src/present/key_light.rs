//! The key light: the one directional light a frame draws, chosen once from
//! every candidate. The candidates are the world's og.DirectionalLights
//! (`og_render::key_light` draws the brightest, two handing over); where
//! the 3D world draws its sky (RenderSettings.sky), the light drawn stands
//! for og.Sky's sun and the sky's sun and moon take its place: the sun
//! keeps the light's direction (og.DayNight's clock moves it while the
//! cycle runs), the light's intensity multiplies the sun's light above the
//! air and its colour tints it, and the sky's air colours and dims both by
//! their height (`og_render::Sky::bodies`), the moon taking over once the
//! sun has set. Without the sky a light is its colour times its intensity
//! suns. A static light whose light its scene's drawn bake holds is no
//! candidate, unless og.DayNight runs (the cycle moves the light, so it is
//! movable whatever it says). The frame's extraction, the probe's `get` and
//! the warnings all read this stage, so what is answered is what is drawn;
//! `og bake lightmaps` keys its scene's lights with the same
//! `og_render::key_light`.

use crate::host::codec::Layout;
use crate::host::wire::record;
use glam::{Mat4, Vec3};
use og_ecs::{Entity, World};
use og_render::DirectionalLight;

/// A candidate for the key light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Source {
    /// An og.DirectionalLight, by its entity's bits.
    Entity(u64),
    /// og.Sky's sun.
    Sun,
    /// og.Sky's moon.
    Moon,
}

/// The records the stage reads.
#[derive(Clone, Copy, Default)]
pub(crate) struct Layouts<'a> {
    pub directional: Option<&'a Layout>,
    pub day_night: Option<&'a Layout>,
    pub sky: Option<&'a Layout>,
    pub season: Option<&'a Layout>,
}

/// The sky's sun as the stage leaves it (`Key::sky`): towards it, its
/// light above the air (the light's tint times its multiplier, in
/// `og_render::SUN_WHITE`), its disc's angular radius (the light's) and
/// og.Sky as the world sets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SkySun {
    pub direction: Vec3,
    pub light: Vec3,
    pub size: f32,
    pub sky: og_render::Sky,
}

/// The drawn directional light and where it comes from. Where it comes
/// from is the probe's (`publish` has no probe).
#[cfg_attr(feature = "publish", allow(dead_code))]
pub(crate) struct Key {
    pub light: DirectionalLight,
    /// Every candidate and its share of the drawn light (0 for one not
    /// drawn), in candidate order.
    pub shares: Vec<(Source, f32)>,
    /// The og.DirectionalLight the sky's sun stands for, when the world
    /// draws its sky and has one.
    pub driven: Option<u64>,
    /// The og.DirectionalLights left out of the drawn light while they
    /// shine with at least a quarter of its radiance.
    pub left_out: Vec<u64>,
    /// How many og.DirectionalLights the world has.
    pub lights: usize,
    /// The sky's sun, where the world draws its sky.
    pub sky: Option<SkySun>,
}

#[cfg_attr(feature = "publish", allow(dead_code))]
impl Key {
    /// The share of the drawn light that comes from the sky's sun and moon.
    fn sky_share(&self) -> f32 {
        self.shares
            .iter()
            .filter(|(s, _)| matches!(s, Source::Sun | Source::Moon))
            .map(|(_, w)| w)
            .sum()
    }

    /// `entity`'s share of the drawn light: the sky's for the light its sun
    /// stands for, 0 for one not drawn.
    pub(crate) fn share_of(&self, entity: u64) -> f32 {
        if self.driven == Some(entity) {
            return self.sky_share();
        }
        self.shares
            .iter()
            .find(|(s, _)| *s == Source::Entity(entity))
            .map_or(0.0, |(_, w)| *w)
    }
}

/// The world's og.DirectionalLights as the renderer's, their direction
/// from `world_of` (towards the light, against the entity's -Z) and every
/// setting not on the record from `base`, their light their colour times
/// their intensity suns (`og_render::SUN_ILLUMINANCE`), in spawn order;
/// those `left_out` names are not.
fn directional_lights(
    world: &World,
    layout: Option<&Layout>,
    world_of: &mut dyn FnMut(u64) -> Mat4,
    base: DirectionalLight,
    left_out: &dyn Fn(u64) -> bool,
) -> Vec<(u64, DirectionalLight)> {
    let mut found = Vec::new();
    for (e, v) in crate::present::extract::read_rows::<record::DirectionalLight>(world, layout) {
        if left_out(e) {
            continue;
        }
        let dir = world_of(e)
            .transform_vector3(og_core::facing::CAMERA_FORWARD)
            .normalize_or_zero();
        found.push((
            e,
            DirectionalLight {
                direction_to_light: if dir == Vec3::ZERO { Vec3::Y } else { -dir },
                color: Vec3::new(v.color.r, v.color.g, v.color.b),
                intensity: v.intensity * og_render::SUN_ILLUMINANCE,
                mobility: crate::present::baked::mobility(v.mobility),
                cast_shadows: v.cast_shadow,
                max_shadow_distance: v.shadow_distance,
                angular_radius: v.angular_radius,
                ..base
            },
        ));
    }
    // Equal lights go to the one spawned first.
    og_core::sort::sort_by_key(&mut found, |(e, _)| Entity::from_bits(*e).index());
    found
}

/// The key light of `world` at its tick: `None` without a directional
/// light, a running og.DayNight or a drawn sky (`sky`: RenderSettings.sky,
/// whose default sun `base` then stands for). `base` gives the settings the
/// records leave out; `baked` the static lights the drawn bakes hold.
pub(crate) fn key(
    world: &World,
    layouts: Layouts<'_>,
    world_of: &mut dyn FnMut(u64) -> Mat4,
    base: DirectionalLight,
    baked: &crate::present::baked::BakedState,
    sky: bool,
) -> Option<Key> {
    let clock = crate::present::atmosphere::day_night_sun(world, layouts.day_night, layouts.season);
    let running = clock.is_some();
    let found = directional_lights(world, layouts.directional, world_of, base, &|e| {
        !running && baked.baked_light(e)
    });
    let mut candidates: Vec<(Source, DirectionalLight)> =
        found.iter().map(|&(e, l)| (Source::Entity(e), l)).collect();
    let mut driven = None;
    let mut sky_sun = None;
    if sky || running {
        // The light the lights alone draw stands for the sun (the
        // renderer's default sun with none), the clock placing it while
        // it runs; the sky's sun and moon take its place.
        let lights: Vec<_> = found.iter().map(|(_, l)| *l).collect();
        let at = og_render::key_light(&lights).map(|k| k.source);
        let stands = at.map_or(
            DirectionalLight {
                intensity: og_render::SUN_ILLUMINANCE,
                color: Vec3::ONE,
                ..base
            },
            |i| found[i].1,
        );
        let toward = clock
            .unwrap_or(stands.direction_to_light)
            .normalize_or(Vec3::Y);
        let drawn: Vec<(Source, DirectionalLight)> = if sky {
            let scale = stands.intensity / og_render::SUN_ILLUMINANCE;
            let s = og_render::Sky {
                sun_size: stands.angular_radius,
                ..crate::present::atmosphere::sky_of(world, layouts.sky)
            };
            let altitude = s.air.altitude;
            let tint = stands.color.max(Vec3::ZERO);
            let bodies = og_render::SkyBodies {
                sun: s.sunlight(toward, tint, scale, altitude),
                ..s.bodies(toward, scale, altitude)
            };
            sky_sun = Some(SkySun {
                direction: toward,
                light: og_render::SUN_WHITE * tint * scale,
                size: stands.angular_radius,
                sky: s,
            });
            let [sun, moon] = bodies.lights(&stands);
            vec![(Source::Sun, sun), (Source::Moon, moon)]
        } else {
            // A map drawn as the sky: the clock turns the light alone, its
            // colour the map's sun's.
            vec![(
                Source::Sun,
                DirectionalLight {
                    direction_to_light: toward,
                    ..stands
                },
            )]
        };
        match at {
            Some(i) => {
                driven = Some(found[i].0);
                candidates.splice(i..=i, drawn);
            }
            None => candidates.extend(drawn),
        }
    }
    let lights: Vec<_> = candidates.iter().map(|(_, l)| *l).collect();
    let k = og_render::key_light(&lights)?;
    Some(Key {
        light: k.light,
        shares: candidates
            .iter()
            .enumerate()
            .map(|(i, (s, _))| (*s, k.share(i)))
            .collect(),
        driven,
        left_out: k
            .left_out
            .iter()
            .filter_map(|&i| match candidates[i].0 {
                Source::Entity(e) => Some(e),
                Source::Sun | Source::Moon => None,
            })
            .collect(),
        lights: found.len(),
        sky: sky_sun,
    })
}
