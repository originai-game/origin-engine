//! og.weathered: the wet, snow and dust the weather and the water leave on
//! what declares og.Weathered, written after physics' step from where it
//! stands (og_env::weather::Worn). Its cover is asked once a second while
//! something falls and the water four times a second, each entity in its own
//! tick by its number, so many cost the same every tick; what was heard is in
//! the component, so a restore goes on from it. The record is lazy: a world that never names it
//! runs nothing here.

use crate::bind::physics_ext::{Reader, grant_mounted, water_over};
use crate::bind::weather::{Cover, offset, put};
use crate::engine::engine;
use crate::host::codec::{Kind, Layout};
use crate::host::wire::record;
use glam::Vec3;
use og_ecs::{Entity, SystemDesc, World};
use og_env::weather::{Body, Met, Worn, falling};
use og_physics::PhysicsSystem;

pub(crate) const NAME: &str = "og.Weathered";
pub(crate) const SYSTEM: &str = "og.weathered";

/// How many ticks go by between an entity's questions.
const COVER_EVERY: u32 = 60;
const WATER_EVERY: u32 = 15;

struct Slots {
    wetness: usize,
    rain: usize,
    dipped: usize,
    line: usize,
    snow: usize,
    dust: usize,
    open: usize,
}

impl Slots {
    fn of(l: &Layout) -> Result<Slots, String> {
        let at = |key| offset(l, key, Kind::F32);
        Ok(Slots {
            wetness: at("wetness")?,
            rain: at("rain")?,
            dipped: at("dipped")?,
            line: at("line")?,
            snow: at("snow")?,
            dust: at("dust")?,
            open: at("open")?,
        })
    }
}

/// Lets og.weathered at a record named only now.
pub(crate) fn enable(world: &mut World, name: &str) -> og_core::Result<()> {
    grant_mounted(world, SYSTEM, name)
}

/// Schedules og.weathered after og.physics, reading what og.physics.env does
/// (`reads`) and the hour; it is granted og.Weathered when a game names it.
pub(crate) fn schedule(
    world: &mut World,
    engine_id: u32,
    physics: &PhysicsSystem,
    mut desc: SystemDesc,
) -> Result<(), String> {
    desc.name = SYSTEM.into();
    if world.id_by_name("og.DayNight").is_ok() {
        desc.reads.push("og.DayNight".into());
    }
    let physics = physics.clone();
    world
        .add_system(desc, move |ctx| {
            let Ok(id) = ctx.id_by_name(NAME) else {
                return Ok(());
            };
            let Ok(eng) = engine(engine_id) else {
                return Ok(());
            };
            let invalid = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
            let Some(layout) = eng.state.borrow().layouts.get(NAME).cloned() else {
                return Ok(());
            };
            let slots = Slots::of(&layout).map_err(invalid)?;
            let r = Reader::System(ctx);
            let rows = r.raw_rows(Some(&layout)).map_err(invalid)?;
            if rows.is_empty() {
                return Ok(());
            }
            let time = ctx.time();
            let due = |e: u64, every: u32| {
                Entity::from_bits(e).index() % every == (time.tick % u64::from(every)) as u32
            };
            let falling = crate::bind::weather::drawn_now(&eng, &r)
                .map_err(invalid)?
                .map_or((0.0, 0.0, 0.0), |d| falling(&d));
            // The season's air; a world without seasons is at freezing while
            // it snows and mild otherwise.
            let air = crate::bind::season::read(&r, &eng.state.borrow().layouts)
                .map_or(if falling.1 > 0.0 { 0.0 } else { 10.0 }, |s| s.temperature);
            let falls = falling.0.max(falling.1).max(falling.2) > 0.0;
            let mut things = Vec::with_capacity(rows.len());
            for (e, bytes) in rows {
                let v = layout.read::<record::Weathered>(&bytes).map_err(invalid)?;
                things.push((e, bytes, v));
            }
            let place = |e: u64| r.position(Entity::from_bits(e));
            if falls && things.iter().any(|t| due(t.0, COVER_EVERY)) {
                let cover = Cover::of(&eng, &r).map_err(invalid)?;
                physics.tick_query()?.with_rays(|rays| {
                    for (e, _, v) in things.iter_mut().filter(|t| due(t.0, COVER_EVERY)) {
                        if let Some(at) = place(*e) {
                            let filter = og_physics::QueryFilter {
                                exclude: Some(Entity::from_bits(*e)),
                                ..Default::default()
                            };
                            let top = at + Vec3::Y * (v.base + v.height);
                            v.open = cover.open(rays, top, filter)?;
                        }
                    }
                    Ok::<_, og_core::Error>(())
                })?;
            }
            // (The points asked about, at the lowest of each thing.)
            let asked: Vec<(usize, f32, Vec3)> = things
                .iter()
                .enumerate()
                .filter(|(_, t)| due(t.0, WATER_EVERY))
                .filter_map(|(i, (e, _, v))| {
                    let at = place(*e)?;
                    Some((i, at.y, at + Vec3::Y * v.base))
                })
                .collect();
            let surfaces =
                water_over(&eng, &r, &physics, asked.iter().map(|a| a.2)).map_err(invalid)?;
            let mut stood = vec![None; things.len()];
            for ((i, y, _), surface) in asked.iter().zip(surfaces) {
                stood[*i] = surface.map(|s| s - y);
            }
            for ((e, was, v), stood) in things.into_iter().zip(stood) {
                let body = Body {
                    soak_time: v.soak_time,
                    dry_time: v.dry_time,
                    snow_time: v.snow_time,
                    melt_time: v.melt_time,
                    shake_time: v.shake_time,
                    dust_time: v.dust_time,
                    wash_time: v.wash_time,
                    warmth: v.warmth,
                    base: v.base,
                    height: v.height,
                };
                let mut worn = Worn {
                    rain: v.rain,
                    dipped: v.dipped,
                    line: v.line,
                    snow: v.snow,
                    dust: v.dust,
                };
                // (Only snow is shaken off.)
                let speed = match place(e).filter(|_| worn.snow > 0.0) {
                    Some(at) => physics
                        .velocity_at_point(Entity::from_bits(e), at)?
                        .map_or(0.0, Vec3::length),
                    None => 0.0,
                };
                let met = Met {
                    falling,
                    open: v.open,
                    air,
                    speed,
                };
                worn = worn.step(&body, &met, time.dt());
                if let Some(surface) = stood {
                    worn = worn.dip(&body, surface, time.dt() * WATER_EVERY as f32);
                }
                let mut bytes = was.clone();
                for (at, x) in [
                    (slots.wetness, worn.wetness(&body)),
                    (slots.rain, worn.rain),
                    (slots.dipped, worn.dipped),
                    (slots.line, worn.line),
                    (slots.snow, worn.snow),
                    (slots.dust, worn.dust),
                    (slots.open, v.open),
                ] {
                    put(&mut bytes, at, &[x.to_bits()]);
                }
                if bytes != was {
                    ctx.set_bytes(Entity::from_bits(e), id, &bytes)?;
                }
            }
            Ok(())
        })
        .map_err(|e| e.reason().to_string())
}
