//! og.weathered: the wet, snow, dust and mud the weather, the water and the
//! ground leave on what declares og.Weathered, written after physics' step from where it
//! stands (og_env::weather::Worn). Its cover is asked once a second while
//! something falls and the water four times a second, each entity in its own
//! tick by its number, so many cost the same every tick; mud is thrown up by
//! the tick's og.SurfaceContacts and by wheels, asked with the water; what was heard is in
//! the component, so a restore goes on from it. The record is lazy: a world that never names it
//! runs nothing here.

use crate::bind::physics_ext::{Reader, grant_mounted, water_over};
use crate::bind::weather::{Cover, STATE, offset, put};
use crate::engine::{Engine, engine};
use crate::host::codec::{Kind, Layout};
use crate::host::wire::record;
use glam::Vec3;
use og_ecs::{Entity, SystemDesc, World};
use og_env::weather::{Body, Met, Tread, Worn, falling};
use og_physics::{Parent, PhysicsSystem, SURFACE_IMPACT, SURFACE_STEP, SurfaceContact};

pub(crate) const NAME: &str = "og.Weathered";
pub(crate) const SYSTEM: &str = "og.weathered";

/// How many ticks go by between an entity's questions.
const COVER_EVERY: u32 = 60;
const WATER_EVERY: u32 = 15;
/// The metres a step goes, and as many as a blow of 1 m/s is worth.
const STEP: f32 = 0.7;
/// The wheels that raise as much between them as one thing's `powdered` tells.
const WHEELS: f32 = 4.0;

struct Slots {
    wetness: usize,
    rain: usize,
    dipped: usize,
    line: usize,
    snow: usize,
    dust: usize,
    mud: usize,
    mud_line: usize,
    mud_wet: usize,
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
            mud: at("mud")?,
            mud_line: at("mudLine")?,
            mud_wet: at("mudWet")?,
            open: at("open")?,
        })
    }
}

/// Which of `things`, in entity order (`Reader::raw_rows`), carries what
/// happens to `e`: itself or the nearest above it.
fn carrier<T, V>(r: &Reader<'_>, things: &[(u64, T, V)], e: u64) -> Option<usize> {
    let mut at = e;
    for _ in 0..=256 {
        let index = |e: u64| Entity::from_bits(e).index();
        if let Ok(i) = things.binary_search_by_key(&index(at), |t| index(t.0))
            && things[i].0 == at
        {
            return Some(i);
        }
        at = r.get::<Parent>(Entity::from_bits(at))?.entity;
        if at == 0 {
            return None;
        }
    }
    None
}

/// Tells the next step how soaked each og.Cloth is that carries og.Weathered
/// or hangs from what does.
pub(crate) fn soak(eng: &Engine, physics: &PhysicsSystem, r: &Reader<'_>) -> Result<(), String> {
    let layout = eng.state.borrow().layouts.get(NAME).cloned();
    let mut things = Vec::new();
    for (e, w) in r.typed_rows::<record::Weathered>(layout.as_ref())? {
        things.push((e, (), w.wetness));
    }
    let cloths = physics.cloths().filter(|_| !things.is_empty());
    physics.set_soaked(cloths.unwrap_or_default().into_iter().filter_map(|c| {
        let wet = things[carrier(r, &things, c.to_bits())?].2;
        (wet > 0.0).then_some((c, wet))
    }));
    Ok(())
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
            let mut trod: Vec<Vec<Tread>> = vec![Vec::new(); things.len()];
            let mut muds: Vec<u32> = things.iter().map(|t| t.2.mud_tag).collect();
            muds.retain(|tag| *tag != 0);
            muds.sort_unstable();
            muds.dedup();
            if !muds.is_empty() {
                // (The open ground's; a world without og.WeatherState has no say.)
                let ground = r
                    .declared_resource::<record::WeatherState>(
                        eng.state.borrow().layouts.get(STATE),
                    )
                    .map_err(invalid)?
                    .map_or(1.0, |s| s.wetness);
                for c in ctx.events::<SurfaceContact>()? {
                    let blow = match c.kind {
                        SURFACE_STEP => STEP.max(STEP * c.approach),
                        SURFACE_IMPACT => STEP * c.approach,
                        _ => continue,
                    };
                    for (e, tag) in [(c.entity, c.other_surface_tag), (c.other, c.surface_tag)] {
                        if muds.binary_search(&tag).is_err() {
                            continue;
                        }
                        let carrier = carrier(&r, &things, e);
                        let Some(i) = carrier.filter(|&i| things[i].2.mud_tag == tag) else {
                            continue;
                        };
                        let Some(at) = place(things[i].0) else {
                            continue;
                        };
                        trod[i].push(Tread {
                            wet: ground,
                            water: c.water_depth,
                            metres: blow,
                            speed: c.slip.length().max(c.approach),
                            at: c.point.y - at.y,
                        });
                    }
                }
                for (i, (e, _, v)) in things.iter().enumerate() {
                    if v.mud_tag == 0 || !due(*e, WATER_EVERY) {
                        continue;
                    }
                    let body = Entity::from_bits(*e);
                    let (Some(wheels), Some(at)) = (physics.vehicle_wheels(body), place(*e)) else {
                        continue;
                    };
                    let query = physics.tick_query()?;
                    let rolls = time.dt() * WATER_EVERY as f32 / wheels.len().max(1) as f32;
                    let rolling: Vec<_> = wheels.iter().filter(|w| w.contact).collect();
                    // (A rut holds water its crown does not: each wheel asks for itself.)
                    let over =
                        water_over(&eng, &r, &physics, rolling.iter().map(|w| w.contact_point))
                            .map_err(invalid)?;
                    for (w, over) in rolling.into_iter().zip(over) {
                        let ground_there = query.raycast(&og_physics::RaycastDesc {
                            origin: w.contact_point + w.contact_normal * 0.1,
                            direction: -w.contact_normal,
                            max_distance: 0.2,
                            filter: og_physics::QueryFilter {
                                exclude: Some(body),
                                ..Default::default()
                            },
                            ..Default::default()
                        })?;
                        if ground_there.is_none_or(|g| g.surface_tag != v.mud_tag) {
                            continue;
                        }
                        let speed = physics
                            .velocity_at_point(body, w.contact_point)?
                            .map_or(0.0, Vec3::length);
                        trod[i].push(Tread {
                            wet: ground,
                            water: over.map_or(0.0, |s| (s - w.contact_point.y).max(0.0)),
                            metres: speed * rolls,
                            speed,
                            at: w.contact_point.y - at.y,
                        });
                    }
                }
            }
            // (What a wheel throws up of the ground while that is dry.)
            let raised = if things.iter().any(|t| due(t.0, WATER_EVERY)) {
                physics.raised()
            } else {
                Vec::new()
            };
            for (((e, was, v), stood), trod) in things.into_iter().zip(stood).zip(trod) {
                let body = Body {
                    soak_time: v.soak_time,
                    dry_time: v.dry_time,
                    snow_time: v.snow_time,
                    melt_time: v.melt_time,
                    shake_time: v.shake_time,
                    dust_time: v.dust_time,
                    wash_time: v.wash_time,
                    mud_distance: v.mud_distance,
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
                    mud: v.mud,
                    mud_line: v.mud_line,
                    mud_wet: v.mud_wet,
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
                for t in &trod {
                    worn = worn.tread(&body, t);
                }
                for w in raised
                    .iter()
                    .filter(|w| w.entity == e && due(e, WATER_EVERY))
                {
                    let metres = w.goes.length() * time.dt() * WATER_EVERY as f32 / WHEELS;
                    worn = worn.powdered(&body, metres, w.dust, w.powder);
                }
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
                    (slots.mud, worn.mud),
                    (slots.mud_line, worn.mud_line),
                    (slots.mud_wet, worn.mud_wet),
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
