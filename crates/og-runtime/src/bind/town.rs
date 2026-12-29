//! og.town: og.Resident's people in the towns og.town.open knows, over
//! og-ai's residents, and og.ResidentLook, which draws them.
//!
//! og.residents runs after the game's systems and before og.nav: it reads
//! where everyone is, steps them together (`og_ai::residents::step`) and
//! gives each og.NavAgent its target. All a person's state is in their
//! component, so saves, rollbacks and the world hash carry it; the town is
//! an asset of the engine, its spots named by their og.table handles.
//!
//! A person whose og.NavAgent waits at a shut og.Door opens it, holds it for
//! whoever comes after and shuts it once clear ([`doors`]): og.interact
//! turns the leaf and opens the link.
//!
//! og.residents.look runs after og.nav. A person keeps their
//! og.CrowdAnimation throughout: near a player they get an og.Skeleton and
//! an og.AnimationPlayer beside it, which are drawn in its height, build
//! and shade, and the time of the step carries over both ways.
//!
//! Both records are lazy (crate::engine::lazy): a world that names none
//! runs nothing here.

use crate::bind::physics_ext::{Reader, grant_mounted};
use crate::engine::{Engine, engine};
use crate::host::codec::{Layout, RowMut};
use crate::host::wire::{self, ResidentStart, ResidentState, ResidentsDesc, TownDesc, record};
use crate::present::fx::individuals::Individual;
use glam::{Vec2, Vec3};
use og_ai::nav::{NavAgent, STATUS_AT_DOOR, STATUS_ON_LINK};
use og_ai::residents::{self, Danger, Doing, Entry, NONE, Now, Person, Spot, Timetable, Town, Why};
use og_anim::{AnimationPlayer, Skeleton};
use og_core::math::{quat_from_axis_angle, wrap_angle};
use og_core::{IdMap, Reflect, lock};
use og_ecs::{Entity, SystemContext, SystemDesc, World};
use og_physics::{CharacterController, Transform};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub(crate) const RESIDENT: &str = "og.Resident";
pub(crate) const LOOK: &str = "og.ResidentLook";
pub(crate) const DANGER: &str = "og.Danger";
const SYSTEM: &str = "og.residents";
const LOOKS: &str = "og.residents.look";
const DAY_NIGHT: &str = "og.DayNight";
const WEATHER: &str = "og.Weather";
const DOOR: &str = "og.Door";
const CROWD: &str = "og.CrowdAnimation";
const MODEL: &str = "og.Model";
/// Town handles: this tag, then the index plus one.
const TAG: u64 = 5 << 32;
/// How much farther than `near` a whole person stays one, and how fast one
/// goes who is drawn walking.
const LINGER: f32 = 3.0;
const WALKING: f32 = 0.25;
/// How fast a standing person turns, rad/s.
const TURN: f32 = 4.0;
/// How far from its hinge one is clear of a door's leaf, and how many doors
/// one has to shut at most (og.Resident.doors).
const CLEAR: f32 = 1.2;
const DOORS: usize = 4;

/// A town, and what its people's looks ask of its spots.
struct Known {
    town: Town,
    /// The spots by their handles.
    by_id: IdMap<u64, u32>,
    /// Which spots are sat at, and which are in a building.
    seats: Vec<bool>,
    indoors: Vec<bool>,
}

impl Known {
    fn index(&self, id: u64) -> u32 {
        self.by_id.get(&id).copied().unwrap_or(NONE)
    }

    fn id(&self, spot: u32) -> u64 {
        self.town.spots.get(spot as usize).map_or(0, |s| s.id)
    }
}

/// og.town on one engine: the towns by handle; `None` once closed.
#[derive(Default)]
pub(crate) struct ModuleState(Mutex<Vec<Option<Arc<Known>>>>);

fn known(eng: &Engine, h: u64) -> Option<Arc<Known>> {
    if h & !0xffff_ffff != TAG {
        return None;
    }
    let i = ((h & 0xffff_ffff) as usize).checked_sub(1)?;
    lock(&eng.modules.town.0).get(i).cloned().flatten()
}

/// Lets og.residents at a record named only now.
pub(crate) fn enable(world: &mut World, name: &str) -> og_core::Result<()> {
    grant_mounted(world, SYSTEM, name)?;
    if name == DANGER {
        return Ok(());
    }
    grant_mounted(world, LOOKS, name)
}

/// Lets og.residents open og.Door.
pub(crate) fn enable_door(world: &mut World) -> og_core::Result<()> {
    grant_mounted(world, SYSTEM, DOOR)
}

/// Lets og.residents.look at og.ResidentLook and the crowd it draws in.
pub(crate) fn enable_look(world: &mut World) -> og_core::Result<()> {
    grant_mounted(world, LOOKS, LOOK)?;
    grant_mounted(world, LOOKS, CROWD)
}

fn invalid(e: String) -> og_core::Error {
    og_core::Error::new(og_core::ErrorKind::Invalid, e)
}

/// Schedules og.residents, before og.nav.
pub(crate) fn install(world: &mut World, mount: crate::engine::Mount<'_>) -> Result<(), String> {
    let id = mount.id;
    let mut desc = SystemDesc::new(SYSTEM)
        .write::<Transform>()
        .write::<NavAgent>();
    for name in [
        CharacterController::NAME,
        DAY_NIGHT,
        WEATHER,
        crate::bind::forms::WEATHER,
        crate::world::origin::RESOURCE,
    ] {
        if world.id_by_name(name).is_ok() {
            desc.reads.push(name.into());
        }
    }
    world
        .add_system(desc, move |ctx| {
            let (Ok(_), Ok(eng)) = (ctx.id_by_name(RESIDENT), engine(id)) else {
                return Ok(());
            };
            run(ctx, &eng).map_err(invalid)
        })
        .map_err(|e| e.reason().to_string())
}

/// Schedules og.residents.look, after og.nav.
pub(crate) fn install_look(
    world: &mut World,
    mount: crate::engine::Mount<'_>,
) -> Result<(), String> {
    if world.id_by_name(Skeleton::NAME).is_err() || world.id_by_name(MODEL).is_err() {
        return Ok(());
    }
    let id = mount.id;
    let mut desc = SystemDesc::new(LOOKS)
        .read::<Transform>()
        .read::<NavAgent>()
        .write::<Skeleton>()
        .write::<AnimationPlayer>();
    if world.id_by_name(CharacterController::NAME).is_ok() {
        desc.reads.push(CharacterController::NAME.into());
    }
    desc.writes.push(MODEL.into());
    world
        .add_system(desc, move |ctx| {
            let (Ok(_), Ok(_), Ok(eng)) = (ctx.id_by_name(LOOK), ctx.id_by_name(CROWD), engine(id))
            else {
                return Ok(());
            };
            draw(ctx, &eng)
        })
        .map_err(|e| e.reason().to_string())
}

/// The hour and the weather as `r` reads them.
fn now(eng: &Engine, r: &Reader<'_>) -> Result<Now, String> {
    let time = r.time();
    let st = eng.state.borrow();
    let day = r.declared_resource::<record::DayNight>(st.layouts.get(DAY_NIGHT))?;
    let day = day.unwrap_or_default();
    drop(st);
    let rate = if day.enabled { day.speed } else { 0.0 };
    let rain = crate::bind::weather::drawn_now(eng, r)?.map_or(0.0, |w| w.facts.precipitation);
    Ok(Now {
        hours: day.start + time.elapsed() * rate,
        rate: rate as f32,
        rain,
        tick: time.tick as u32,
        hz: time.rate as f32,
    })
}

/// One og.Resident as a tick finds it.
struct Row {
    entity: Entity,
    bytes: Vec<u8>,
    at: Transform,
    agent: NavAgent,
}

fn person(d: &record::Resident, known: &Known, at: Vec3) -> Person {
    let mut p = Person::new(
        u64::from(d.seed),
        known.index(d.home),
        known.index(d.work),
        at,
    );
    p.speed = d.pace;
    p.sent = known.index(d.sent);
    p.spot = known.index(d.spot);
    (p.slot, p.until) = (d.place, d.until_tick);
    (p.waited, p.refused) = (d.waited_ticks, known.index(d.refused));
    p.entry = d.entry.wrapping_sub(1);
    p.doing = [
        Doing::Idle,
        Doing::Going,
        Doing::There,
        Doing::Talking,
        Doing::Attending,
    ][d.state as usize % 5];
    p.why = [Why::Routine, Why::Rain, Why::Danger, Why::Sent][d.reason as usize % 4];
    p
}

fn reason(e: og_core::Error) -> String {
    e.reason().to_string()
}

/// Where the players are.
fn players(ctx: &SystemContext<'_>, r: &Reader<'_>) -> og_core::Result<Vec<Vec3>> {
    let mut at = Vec::new();
    if ctx.id_by_name(CharacterController::NAME).is_ok() {
        let q = og_ecs::QueryDesc::new().read::<CharacterController>();
        for a in ctx.query_with(&q)? {
            at.extend(a.entities().iter().filter_map(|e| r.position(*e)));
        }
    }
    Ok(at)
}

/// An og.Door as a tick finds it.
struct Leaf {
    entity: Entity,
    bytes: Vec<u8>,
    door: record::Door,
    at: Vec3,
}

/// Opens the doors people wait at and shuts those they opened
/// (og.Resident.doors) once nobody is in the way.
fn doors(
    ctx: &mut SystemContext<'_>,
    layout: Option<&Layout>,
    world: u32,
    rows: &mut [(Row, record::Resident)],
) -> Result<(), String> {
    let waits = |a: &NavAgent| a.status == STATUS_AT_DOOR;
    if !(rows.iter()).any(|(r, d)| waits(&r.agent) || !d.doors.is_empty()) {
        return Ok(());
    }
    let r = Reader::System(ctx);
    let mut leaves = Vec::new();
    for (e, bytes) in r.raw_rows(layout)? {
        let entity = Entity::from_bits(e);
        if let (Some(layout), Some(at)) = (layout, r.position(entity)) {
            let door = layout.read::<record::Door>(&bytes)?;
            leaves.push(Leaf {
                entity,
                bytes,
                door,
                at,
            });
        }
    }
    let players = players(ctx, &r).map_err(reason)?;
    drop(r);
    let is = |l: &Leaf, a: &NavAgent| {
        l.door.link == a.active_link && crate::bind::nav::same_mesh(world, l.door.mesh, a.nav)
    };
    let mut turned = std::collections::BTreeSet::new();

    for i in 0..rows.len() {
        for held in std::mem::take(&mut rows[i].1.doors) {
            let Some(k) = (leaves.iter()).position(|l| l.entity.to_bits() == held) else {
                continue;
            };
            let (row, d) = &rows[i];
            let l = &leaves[k];
            let by = |p: Vec3| Vec2::new(p.x - l.at.x, p.z - l.at.z).length() < CLEAR;
            let crossing = matches!(row.agent.status, STATUS_AT_DOOR | STATUS_ON_LINK);
            let there = matches!(d.state, ResidentState::There | ResidentState::Talking);
            let keeps = if !l.door.open {
                // Theirs until the leaf is shut.
                l.door.ajar != 0.0
            } else if crossing && is(l, &row.agent) || by(row.at.position) && !there {
                true
            } else if (rows.iter().enumerate()).any(|(n, (_, o))| n != i && o.doors.contains(&held))
            {
                false
            } else if let Some(next) = (0..rows.len()).find(|&n| {
                let (o, its) = &rows[n];
                n != i && its.doors.len() < DOORS && o.agent.seeking && by(o.at.position)
            }) {
                // Whoever comes right after has it next.
                rows[next].1.doors.push(held);
                false
            } else {
                if !players.iter().any(|p| by(*p)) {
                    leaves[k].door.open = false;
                    turned.insert(k);
                }
                true
            };
            if keeps {
                rows[i].1.doors.push(held);
            }
        }
    }
    for (row, d) in rows.iter_mut().filter(|(r, _)| waits(&r.agent)) {
        match leaves.iter().position(|l| is(l, &row.agent)) {
            Some(k) if leaves[k].door.toggle == 0 && !leaves[k].door.open => {
                leaves[k].door.open = true;
                turned.insert(k);
                let door = leaves[k].entity.to_bits();
                if !d.doors.contains(&door) && d.doors.len() < DOORS {
                    d.doors.push(door);
                }
            }
            Some(_) => {}
            // Its entity is streamed out: nobody sees it open. The door sets
            // its link again as it comes back.
            None => {
                let (mesh, link) = (row.agent.nav as f64, row.agent.active_link);
                crate::bind::nav::og_nav_set_link_open(world, mesh, link, true)?;
            }
        }
    }
    for k in turned {
        let (l, Some(layout)) = (&mut leaves[k], layout) else {
            continue;
        };
        RowMut::new(layout, &mut l.bytes).set_bool("open", l.door.open);
        let id = ctx.id_by_name(DOOR).map_err(reason)?;
        ctx.set_bytes(l.entity, id, &l.bytes).map_err(reason)?;
    }
    Ok(())
}

fn run(ctx: &mut SystemContext<'_>, eng: &Engine) -> Result<(), String> {
    let (layout, danger, origin, door) = {
        let st = eng.state.borrow();
        let of = |name: &str| st.layouts.get(name).cloned();
        (
            of(RESIDENT),
            of(DANGER),
            of(crate::world::origin::RESOURCE),
            of(DOOR),
        )
    };
    let Some(layout) = layout else {
        return Ok(());
    };
    let r = Reader::System(ctx);
    let raw = r.raw_rows(Some(&layout))?;
    if raw.is_empty() {
        return Ok(());
    }
    let zero = r.zero(origin.as_ref())?.as_vec3();
    let now = now(eng, &r)?;
    let mut dangers = Vec::new();
    for (e, d) in r.typed_rows::<record::Danger>(danger.as_ref())? {
        if let Some(at) = r.position(Entity::from_bits(e)) {
            dangers.push(Danger {
                position: at + zero,
                radius: d.radius,
            });
        }
    }
    let mut all = Vec::new();
    for (e, bytes) in raw {
        let entity = Entity::from_bits(e);
        let d = layout.read::<record::Resident>(&bytes)?;
        let (Some(at), Some(agent)) = (r.get(entity), r.get(entity)) else {
            continue;
        };
        let row = Row {
            entity,
            bytes,
            at,
            agent,
        };
        all.push((row, d));
    }
    drop(r);
    doors(ctx, door.as_ref(), eng.id, &mut all)?;
    let r = Reader::System(ctx);
    let mut towns: BTreeMap<u64, Vec<(Row, record::Resident)>> = BTreeMap::new();
    for (row, d) in all {
        towns.entry(d.town).or_default().push((row, d));
    }
    for (h, rows) in towns {
        let Some(known) = known(eng, h) else {
            continue;
        };
        let who: IdMap<u64, u32> = (0..)
            .zip(&rows)
            .map(|(i, (r, _))| (r.entity.to_bits(), i))
            .collect();
        let mut people: Vec<Person> = (rows.iter())
            .map(|(row, d)| {
                let mut p = person(d, &known, row.at.position + zero);
                p.barred = row.agent.status == STATUS_AT_DOOR;
                p.with = who.get(&d.with).copied().unwrap_or(NONE);
                p.attending = (d.attending != 0)
                    .then(|| r.position(Entity::from_bits(d.attending)))
                    .flatten()
                    .map(|at| at + zero);
                p
            })
            .collect();
        residents::step(&known.town, &mut people, &dangers, &now);
        let bits: Vec<u64> = rows.iter().map(|(r, _)| r.entity.to_bits()).collect();
        for ((mut row, d), p) in rows.into_iter().zip(&people) {
            let there = matches!(p.doing, Doing::There | Doing::Talking);
            let mut agent = row.agent;
            // Nobody stops in a doorway.
            agent.seeking = p.goal.is_some() && !there || agent.status == STATUS_ON_LINK;
            agent.speed = p.speed * p.hurry;
            if let Some(goal) = p.goal {
                agent.target = goal - zero;
            }
            if agent != row.agent {
                ctx.set(row.entity, agent).map_err(reason)?;
            }
            // Standing still, one turns to what one faces.
            let ahead = row.at.quaternion * Vec3::Z;
            if let Some(face) = p.face.filter(|_| agent.velocity.length_squared() < 0.04) {
                let yaw = og_core::math::atan2(ahead.x, ahead.z);
                let most = TURN / now.hz.max(1.0);
                let left = wrap_angle(face - yaw);
                if left.abs() > 1e-3 {
                    row.at.quaternion =
                        quat_from_axis_angle(Vec3::Y, yaw + left.clamp(-most, most));
                    ctx.set(row.entity, row.at).map_err(reason)?;
                }
            }
            let mut out = RowMut::new(&layout, &mut row.bytes);
            out.set_u64("spot", known.id(p.spot));
            out.set_u32("state", p.doing as u32);
            out.set_u32("reason", p.why as u32);
            out.set_u64("with", bits.get(p.with as usize).copied().unwrap_or(0));
            out.set_u32("place", p.slot);
            out.set_u32("entry", p.entry.wrapping_add(1));
            out.set_u32("untilTick", p.until);
            out.set_handles("doors", &d.doors);
            out.set_u32("waitedTicks", p.waited);
            out.set_u64("refused", known.id(p.refused));
            let id = ctx.id_by_name(RESIDENT).map_err(reason)?;
            ctx.set_bytes(row.entity, id, &row.bytes).map_err(reason)?;
        }
    }
    Ok(())
}

/// Which clip a person is drawn in, and how fast.
fn clip(
    l: &record::ResidentLook,
    d: &record::Resident,
    known: &Known,
    agent: &NavAgent,
) -> (u64, f32) {
    let or = |clip: u64, other: u64| if clip == 0 { other } else { clip };
    let v = agent.velocity;
    if Vec2::new(v.x, v.z).length() > WALKING {
        // Its feet at the pace it means to go: a crowd's clip keeps its
        // step only at one speed.
        return if agent.speed > d.pace * 1.2 && l.run != 0 {
            (l.run, agent.speed / l.run_speed.max(0.1))
        } else {
            (l.walk, agent.speed / l.walk_speed.max(0.1))
        };
    }
    let spot = known.index(d.spot) as usize;
    let there = matches!(d.state, ResidentState::There | ResidentState::Talking);
    let sits = there && known.seats.get(spot).copied().unwrap_or(false);
    let works = there
        && known
            .town
            .spots
            .get(spot)
            .is_some_and(|s| s.kind == residents::WORK);
    let own = match d.state {
        _ if sits => l.sit,
        ResidentState::Talking | ResidentState::Attending => l.talk,
        _ if works => l.work,
        _ => 0,
    };
    (or(own, l.idle), 1.0)
}

/// The entities whose og.CrowdAnimation og.residents.look minds: one with an
/// og.Skeleton beside it is no mistake.
#[cfg(not(feature = "publish"))]
pub(crate) fn led(world: &World) -> std::collections::BTreeSet<u64> {
    let mut led = std::collections::BTreeSet::new();
    if let Ok(id) = world.id_by_name(LOOK)
        && let Ok(rows) = world.query_id(id)
    {
        for a in rows {
            led.extend(a.entities().iter().map(|e| e.to_bits()));
        }
    }
    led
}

fn draw(ctx: &mut SystemContext<'_>, eng: &Engine) -> og_core::Result<()> {
    let (layouts, clips) = {
        let st = eng.state.borrow();
        let of = |name: &str| st.layouts.get(name).cloned();
        let all = [LOOK, RESIDENT, CROWD, MODEL].map(of);
        (all, st.anim.clone())
    };
    let [Some(looks), Some(residents), Some(crowds), Some(models)] = layouts else {
        return Ok(());
    };
    let id = |ctx: &SystemContext<'_>, l: &Layout| ctx.id_by_name(&l.schema);
    let time = ctx.time();
    let r = Reader::System(ctx);
    let rows = r.raw_rows(Some(&looks)).map_err(invalid)?;
    let players = players(ctx, &r)?;
    drop(r);
    for (e, mut bytes) in rows {
        let e = Entity::from_bits(e);
        let l = looks
            .read::<record::ResidentLook>(&bytes)
            .map_err(invalid)?;
        let r = Reader::System(ctx);
        let (Some(row), Some(mut crowd)) = (
            r.row_bytes(Some(&residents), e),
            r.row_bytes(Some(&crowds), e),
        ) else {
            continue;
        };
        let (Some(at), Some(agent)) = (r.position(e), r.get::<NavAgent>(e)) else {
            continue;
        };
        let d = residents.read::<record::Resident>(&row).map_err(invalid)?;
        let Some(known) = known(eng, d.town) else {
            continue;
        };
        let model = r.row_bytes(Some(&models), e).filter(|_| l.hidden_indoors);
        drop(r);
        let c = crowds
            .read::<record::CrowdAnimation>(&crowd)
            .map_err(invalid)?;
        let (clip, speed) = clip(&l, &d, &known, &agent);

        let inside = l.hidden_indoors
            && d.doors.is_empty()
            && matches!(d.state, ResidentState::There | ResidentState::Talking)
            && known.indoors.get(known.index(d.spot) as usize) == Some(&true);
        if let Some(mut model) = model {
            let was = model.clone();
            RowMut::new(&models, &mut model).set_bool("visible", !inside);
            if model != was {
                ctx.set_bytes(e, id(ctx, &models)?, &model)?;
            }
        }

        // The crowd's own time in the clip, as extraction has it.
        let seed = if c.seed == 0 {
            u64::from(e.index())
        } else {
            u64::from(c.seed)
        };
        let own = Individual::of(seed, c.variation);
        let length = |clip: u64| {
            let asset = clips.as_ref().and_then(|a| a.clip(clip));
            asset.map_or(0.0, |a| f64::from(a.duration))
        };
        let of_crowd = |clip: u64, offset: f32, speed: f32| {
            let long = length(clip);
            let t = f64::from(offset)
                + time.elapsed() * f64::from(speed * own.pace)
                + f64::from(own.phase) * long;
            if long > 0.0 { t.rem_euclid(long) } else { 0.0 }
        };
        let reach = l.near + if l.whole { LINGER } else { 0.0 };
        // Who does not show need not be whole, and a makeup's body is the
        // crowd's alone to draw.
        let near = l.near > 0.0
            && !inside
            && c.makeup == 0
            && c.skeleton != 0
            && players.iter().any(|p| p.distance(at) < reach);
        let own_speed = speed / own.scale.y;
        let mut offset = c.offset;
        match (l.whole, near) {
            (false, true) => {
                ctx.insert(
                    e,
                    Skeleton {
                        asset: c.skeleton,
                        skin: c.skin,
                        ..Skeleton::default()
                    },
                )?;
                ctx.insert(
                    e,
                    AnimationPlayer {
                        clip: c.clip,
                        time: of_crowd(c.clip, c.offset, c.speed) as f32,
                        speed: own_speed,
                        fade: c.fade,
                        ..AnimationPlayer::default()
                    },
                )?;
            }
            (true, true) => {
                if let Some(was) = ctx.try_get::<AnimationPlayer>(e)? {
                    let mut p = was;
                    (p.clip, p.speed) = (clip, own_speed);
                    if p != was {
                        ctx.set(e, p)?;
                    }
                }
            }
            (true, false) => {
                if let Some(p) = ctx
                    .try_get::<AnimationPlayer>(e)?
                    .filter(|p| p.clip == clip)
                {
                    let long = length(clip);
                    let behind = f64::from(p.time) - of_crowd(clip, 0.0, speed);
                    offset = if long > 0.0 {
                        behind.rem_euclid(long) as f32
                    } else {
                        0.0
                    };
                }
                ctx.remove::<Skeleton>(e)?;
                ctx.remove::<AnimationPlayer>(e)?;
            }
            (false, false) => {}
        }
        // (The tick it becomes whole its player has the clip it was in.)
        if clip != c.clip || speed != c.speed || offset != c.offset {
            let mut out = RowMut::new(&crowds, &mut crowd);
            out.set_u64("clip", clip);
            out.set_f32("speed", speed);
            out.set_f32("offset", offset);
            ctx.set_bytes(e, id(ctx, &crowds)?, &crowd)?;
        }
        if near != l.whole {
            RowMut::new(&looks, &mut bytes).set_bool("whole", near);
            ctx.set_bytes(e, id(ctx, &looks)?, &bytes)?;
        }
    }
    Ok(())
}

// ── og.town ─────────────────────────────────────────────────────────────

/// The kinds of spot no resident goes to.
const NOT_THEIRS: [&str; 3] = ["start", "respawn", "spawn"];

pub fn og_town_open(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let eng = engine(world)?;
    let d: TownDesc = wire::decode(desc, "desc")?;
    let mut all = Known {
        town: Town::default(),
        by_id: IdMap::new(),
        seats: Vec::new(),
        indoors: Vec::new(),
    };
    for path in &d.spots {
        for (id, s) in crate::bind::table::typed_rows::<record::Spot>(&eng, path, "og.Spot")? {
            if NOT_THEIRS.contains(&s.kind.as_str()) {
                continue;
            }
            all.by_id.insert(id, all.town.spots.len() as u32);
            all.seats.push(s.r#use == "sit");
            all.indoors.push(!s.building.is_empty());
            all.town.spots.push(Spot {
                id,
                round: s.r#use != "sit" && s.kind != residents::HOME && s.kind != residents::WORK,
                kind: s.kind,
                role: s.role,
                position: s.position,
                yaw: s.yaw,
                capacity: s.capacity,
                sheltered: s.sheltered,
            });
        }
    }
    if all.town.spots.is_empty() {
        return Err("no spot to live by: name tables of og.Spot in `spots`".into());
    }
    for t in d.timetables {
        if t.entries.is_empty() {
            return Err(format!("the timetable of role '{}' has no entries", t.role));
        }
        let mut entries: Vec<Entry> = (t.entries.into_iter())
            .map(|e| Entry {
                hour: e.at,
                kind: e.kind,
                chance: e.chance,
            })
            .collect();
        entries.sort_by(|a, b| a.hour.total_cmp(&b.hour));
        let role = t.role;
        all.town.timetables.push(Timetable { role, entries });
    }
    if all.town.timetables.iter().all(|t| !t.role.is_empty()) {
        all.town.timetables.push(Timetable::plain());
    }
    let handle = {
        let mut towns = lock(&eng.modules.town.0);
        towns.push(Some(Arc::new(all)));
        TAG | towns.len() as u64
    };
    let given = desc.unwrap_or_default();
    (eng.assets.borrow_mut()).made("Town", handle, "og.town.open", &[given]);
    Ok(handle)
}

fn opened(eng: &Engine, town: f64) -> Result<Arc<Known>, String> {
    known(eng, town as u64)
        .ok_or_else(|| format!("{town} is not a town og.town.open made (or it was closed)"))
}

pub fn og_town_close(world: u32, town: f64) -> Result<(), String> {
    let eng = engine(world)?;
    opened(&eng, town)?;
    let h = town as u64;
    crate::world::assets::refuse_named(&eng, "og.town.close", "town", &["Town"], &[h])?;
    lock(&eng.modules.town.0)[(h & 0xffff_ffff) as usize - 1] = None;
    Ok(())
}

pub fn og_town_residents(
    world: u32,
    town: f64,
    desc: Option<&[u8]>,
) -> Result<Vec<ResidentStart>, String> {
    let eng = engine(world)?;
    let known = opened(&eng, town)?;
    let d: ResidentsDesc = wire::decode(desc, "desc")?;
    let now = now(&eng, &Reader::of(&eng, world)?)?;
    let count = if d.count == 0 {
        usize::MAX
    } else {
        d.count as usize
    };
    let people = residents::settle(&known.town, count, u64::from(d.seed), &now);
    Ok((people.into_iter())
        .map(|p| ResidentStart {
            position: p.position,
            quaternion: quat_from_axis_angle(Vec3::Y, p.face.unwrap_or(0.0)),
            home: known.id(p.home),
            work: known.id(p.work),
            role: (known.town.spots.get(p.work as usize))
                .map_or_else(String::new, |s| s.role.clone()),
            seed: p.seed as u32,
            pace: p.speed,
        })
        .collect())
}
