//! The lights in the windows (og.WindowLight): which rooms of each building
//! have one on, by who is at home there, the hour and the sun
//! (`og_ai::windows`), given to the models that have panes
//! (`og.ModelMaterial`'s `window_rooms`) as bits of their instances' look
//! (`og_render::InstanceFx::lit`).
//!
//! Presentation only: worked out as a frame is drawn, from the world as it
//! is; no component is written for it. By day it costs the question whether
//! it is day. By night a building is asked again once a minute of the clock
//! has passed, the sun has moved or somebody has come or gone.

use crate::bind::town::{Indoors, Inside, inside};
use crate::host::wire::record;
use crate::present::extract::kept::RowIn;
use crate::present::extract::{DrawLayouts, Hierarchy, read_resource};
use crate::present::fx::ModelInfo;
use crate::present::key_light;
use glam::Vec3;
use og_ai::windows::{DUSK, EVENING, Nights, lit, up};
use og_core::IdMap;
use og_core::hash::StableHasher;
use og_ecs::{Entity, World};

pub(crate) const STATE: &str = "og.WindowLight";

/// What the bits are worked out from besides who is where. The clock in
/// minutes and the sun's height in five hundredths, so that a frame's lights
/// are the same whenever they were asked for.
#[derive(Clone, Copy, PartialEq)]
struct Asked {
    minute: i32,
    sun: i32,
    nights: Nights,
}

/// The windows between frames.
#[derive(Default)]
pub(crate) struct Windows {
    asked: Option<Asked>,
    inside: Inside,
    /// What `inside` was read from.
    seen: u64,
    /// Lit rooms by building entity and number of rooms.
    lit: IdMap<u64, (u32, u32)>,
}

/// The height of the sun `world` has: og.DayNight's, else the one its
/// og.DirectionalLights stand for.
pub(crate) fn sun(
    world: &World,
    layouts: &DrawLayouts,
    baked: &crate::present::baked::BakedState,
    h: &mut Hierarchy,
) -> f32 {
    // The clock's needs no light worked out for it.
    let (day_night, season) = (layouts.atmo.day_night(), layouts.atmo.season());
    if let Some(sun) = crate::present::atmosphere::day_night_sun(world, day_night, season) {
        return sun.y;
    }
    let stage = key_light::Layouts {
        directional: layouts.directional.as_ref(),
        day_night,
        sky: layouts.atmo.sky(),
        season,
    };
    let base = og_render::DirectionalLight::default();
    key_light::key(world, stage, &mut |e| h.world_of(e), base, baked, true)
        .and_then(|k| k.sky)
        .map_or(1.0, |s| s.direction.y)
}

/// Lights the windows of `rows`; answers the light a pane gives off
/// (`og_render::SceneAtmosphere::window_light`).
pub(crate) fn light(
    (world, layouts): (&World, &DrawLayouts),
    baked: &crate::present::baked::BakedState,
    h: &mut Hierarchy,
    models: &IdMap<u64, ModelInfo>,
    rows: &mut [RowIn],
    own: &mut Windows,
) -> Vec3 {
    let rooms = |asset: u64| {
        let info = models.get(&asset)?;
        info.part_rooms.iter().copied().max().filter(|n| *n > 0)
    };
    if !rows.iter().any(|r| rooms(r.asset).is_some()) {
        return Vec3::ZERO;
    }
    let look: record::WindowLight =
        read_resource(world, layouts.window_light.as_ref()).unwrap_or_default();
    let sun = sun(world, layouts, baked, h);
    if !look.enabled || sun >= DUSK[0] {
        return Vec3::ZERO;
    }
    let hour = read_resource::<record::DayNight>(world, layouts.atmo.day_night())
        .filter(|d| d.enabled)
        .map_or(EVENING, |d| {
            og_env::day::hours(d.start, d.speed, true, world.time().elapsed()) as f32
        });
    let asked = Asked {
        minute: (hour * 60.0) as i32,
        sun: (sun * 500.0).floor() as i32,
        nights: Nights {
            sleep: look.sleep,
            wake: look.wake,
            share: look.share,
        },
    };
    let people = (layouts.resident.as_ref())
        .and_then(|layout| inside(world, layout, layouts.engine, &mut own.seen));
    if own.asked != Some(asked) || people.is_some() {
        own.lit.clear();
    }
    own.asked = Some(asked);
    if let Some(people) = people {
        own.inside = people;
    }
    let (hour, sun) = (asked.minute as f32 / 60.0, asked.sun as f32 / 500.0);
    for r in rows {
        let Some(rooms) = rooms(r.asset) else {
            continue;
        };
        // A storey is a child of its building.
        let building = h.parent_of(r.entity).unwrap_or(r.entity);
        if let Some((n, bits)) = own.lit.get(&building)
            && *n == rooms
        {
            r.look.fx.lit = *bits;
            continue;
        }
        let name = world.name(Entity::from_bits(building)).unwrap_or_default();
        let mut seed = StableHasher::new();
        match name {
            "" => seed.write_u64(building),
            name => seed.write_str(name),
        }
        let awake = own.inside.get(name).map(|all| {
            let up = |p: &&Indoors| !p.home || up(p.seed, hour, &asked.nights);
            all.iter().filter(up).map(|p| p.seed).collect::<Vec<_>>()
        });
        let bits = lit(
            seed.finish(),
            rooms,
            awake.as_deref(),
            hour,
            sun,
            &asked.nights,
        );
        own.lit.insert(building, (rooms, bits));
        r.look.fx.lit = bits;
    }
    Vec3::new(look.color.r, look.color.g, look.color.b).max(Vec3::ZERO) * look.brightness.max(0.0)
}
