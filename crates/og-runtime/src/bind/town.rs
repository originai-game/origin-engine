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
//! One at rest costs a look: both systems keep what they read and worked
//! out ([`Kept`], [`residents::Memo`], [`Seen`]) and go through a person
//! again once a row of theirs, their place, the hour or a danger is
//! another. None of it is state, so a restored town, which starts without,
//! lives on the same.
//!
//! og.residents.look runs after og.nav. A person keeps their
//! og.CrowdAnimation throughout: near a player they get an og.Skeleton and
//! an og.AnimationPlayer beside it, which are drawn in its height, build
//! and shade, and the time of the step carries over both ways.
//!
//! Both records are lazy (crate::engine::lazy): a world that names none
//! runs nothing here.

use crate::bind::kept::Kept;
use crate::bind::physics_ext::{Reader, grant_mounted};
use crate::engine::{Engine, engine};
use crate::host::codec::{Layout, RowMut};
use crate::host::wire::{self, ResidentStart, ResidentState, ResidentsDesc, TownDesc, record};
use crate::present::fx::individuals::Individual;
use glam::{Quat, Vec2, Vec3};
use og_ai::nav::{NavAgent, STATUS_ARRIVED, STATUS_AT_DOOR, STATUS_ON_LINK, STATUS_PARTIAL};
use og_ai::residents::{
    self, Danger, Doing, Entry, Memo, NONE, Now, Person, Spot, Timetable, Town, Why,
};
use og_anim::{AnimationPlayer, Skeleton};
use og_core::math::{quat_from_axis_angle, wrap_angle};
use og_core::reflect::Bool8;
use og_core::{IdMap, Reflect, lock};
use og_ecs::{Entity, FieldRef, QueryDesc, SystemContext, SystemDesc, World};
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
    /// The buildings the spots are in, by name; empty: outdoors.
    buildings: Vec<String>,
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
    // Who crosses a street is sent round a standing car.
    grant_mounted(world, crate::bind::traffic::SYSTEM, name)?;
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
    let fields = Fields::of(world).map_err(|e| e.reason().to_string())?;
    let kept = Mutex::new(Folk::default());
    world
        .add_system(desc, move |ctx| {
            let (Ok(_), Ok(eng)) = (ctx.id_by_name(RESIDENT), engine(id)) else {
                return Ok(());
            };
            run(ctx, &eng, &fields, &mut lock(&kept)).map_err(invalid)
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
    let fields = Fields::of(world).map_err(|e| e.reason().to_string())?;
    let kept = Mutex::new(Drawn::default());
    world
        .add_system(desc, move |ctx| {
            let (Ok(_), Ok(_), Ok(eng)) = (ctx.id_by_name(LOOK), ctx.id_by_name(CROWD), engine(id))
            else {
                return Ok(());
            };
            draw(ctx, &eng, &fields, &mut lock(&kept)).map_err(invalid)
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

/// The columns read of everyone every tick.
struct Fields {
    position: FieldRef,
    quaternion: FieldRef,
    nav: FieldRef,
    link: FieldRef,
    status: FieldRef,
    remaining: FieldRef,
    seeking: FieldRef,
    speed: FieldRef,
    target: FieldRef,
    velocity: FieldRef,
}

impl Fields {
    fn of(world: &World) -> og_core::Result<Self> {
        Ok(Self {
            position: world.field::<Transform>("position")?,
            quaternion: world.field::<Transform>("quaternion")?,
            nav: world.field::<NavAgent>("nav")?,
            link: world.field::<NavAgent>("activeLink")?,
            status: world.field::<NavAgent>("status")?,
            remaining: world.field::<NavAgent>("remaining")?,
            seeking: world.field::<NavAgent>("seeking")?,
            speed: world.field::<NavAgent>("speed")?,
            target: world.field::<NavAgent>("target")?,
            velocity: world.field::<NavAgent>("velocity")?,
        })
    }
}

/// Where one stands and what og.nav has them do.
#[derive(Clone, Copy)]
struct Body {
    position: Vec3,
    quaternion: Quat,
    nav: u64,
    link: u32,
    status: u32,
    remaining: f32,
    seeking: bool,
    speed: f32,
    target: Vec3,
    velocity: Vec3,
}

/// The bodies of `kept`'s rows, in their order; `None` for one without an
/// og.Transform or an og.NavAgent.
fn bodies<T, N>(
    ctx: &SystemContext<'_>,
    fields: &Fields,
    schema: &str,
    kept: &Kept<T, N>,
) -> og_core::Result<Vec<Option<Body>>> {
    let mut q = QueryDesc::new().read::<Transform>().read::<NavAgent>();
    q.read.push(schema.into());
    let views: Vec<_> = ctx.query_with(&q)?.collect();
    let mut out = vec![None; kept.rows.len()];
    for a in views {
        let position = a.read::<Vec3>(fields.position)?;
        let quaternion = a.read::<Quat>(fields.quaternion)?;
        let nav = a.read::<u64>(fields.nav)?;
        let link = a.read::<u32>(fields.link)?;
        let status = a.read::<u32>(fields.status)?;
        let remaining = a.read::<f32>(fields.remaining)?;
        let seeking = a.read::<Bool8>(fields.seeking)?;
        let speed = a.read::<f32>(fields.speed)?;
        let target = a.read::<Vec3>(fields.target)?;
        let velocity = a.read::<Vec3>(fields.velocity)?;
        for (row, body) in kept.rows.iter().zip(&mut out) {
            let (archetype, i) = row.at;
            if archetype == a.archetype_index() {
                *body = Some(Body {
                    position: position[i],
                    quaternion: quaternion[i],
                    nav: nav[i],
                    link: link[i],
                    status: status[i],
                    remaining: remaining[i],
                    seeking: seeking[i].get(),
                    speed: speed[i],
                    target: target[i],
                    velocity: velocity[i],
                });
            }
        }
    }
    Ok(out)
}

/// What og.residents keeps from tick to tick.
#[derive(Default)]
struct Folk {
    people: Kept<record::Resident, Note>,
    doors: Kept<record::Door>,
}

/// What is worked out of an og.Resident until its row is another.
#[derive(Clone, Copy, Default)]
struct Note {
    /// The version of the row it is of; 0: of none.
    of: u64,
    person: Option<Person>,
    /// Whether the row says what `person` would be written as.
    exact: bool,
    memo: Memo,
    /// The og.town `memo` is of.
    town: u64,
    /// The turn they stood in and the way they were to face when there was
    /// no more to turn.
    faced: Option<([u32; 4], u32)>,
}

/// One og.Resident as a tick finds it.
struct Row {
    /// Among [`Folk::people`].
    at: usize,
    entity: Entity,
    body: Body,
    /// og.Resident.doors.
    doors: Vec<u64>,
    /// Whether they are at their spot.
    there: bool,
}

fn person(d: &record::Resident, known: &Known, at: Vec3, zero: Vec3) -> Person {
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
    p.via = d.rounding.then(|| d.via + zero);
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

/// Opens the doors people wait at and shuts those they opened
/// (og.Resident.doors) once nobody is in the way.
fn doors(
    ctx: &SystemContext<'_>,
    layout: Option<&Layout>,
    world: u32,
    kept: &mut Kept<record::Door>,
    rows: &mut [Row],
) -> Result<(), String> {
    let waits = |b: &Body| b.status == STATUS_AT_DOOR;
    if !(rows.iter()).any(|r| waits(&r.body) || !r.doors.is_empty()) {
        return Ok(());
    }
    if let Some(layout) = layout {
        kept.read(ctx, layout, None)?;
    }
    let r = Reader::System(ctx);
    let leaves = &kept.rows;
    let place = |k: usize| r.position(leaves[k].entity);
    let players = players(ctx, &r).map_err(reason)?;
    let is = |k: usize, b: &Body| {
        let l = &leaves[k].value;
        l.link == b.link && crate::bind::nav::same_mesh(world, l.mesh, b.nav)
    };
    // The doors turned, and whether to open or to shut.
    let mut turned: BTreeMap<usize, bool> = BTreeMap::new();

    for i in 0..rows.len() {
        for held in std::mem::take(&mut rows[i].doors) {
            let found = (leaves.iter()).position(|l| l.entity.to_bits() == held);
            let Some((k, hinge)) = found.and_then(|k| Some((k, place(k)?))) else {
                continue;
            };
            let row = &rows[i];
            let by = |p: Vec3| Vec2::new(p.x - hinge.x, p.z - hinge.z).length() < CLEAR;
            let crossing = matches!(row.body.status, STATUS_AT_DOOR | STATUS_ON_LINK);
            let open = turned.get(&k).copied().unwrap_or(leaves[k].value.open);
            let keeps = if !open {
                // Theirs until the leaf is shut.
                leaves[k].value.ajar != 0.0
            } else if crossing && is(k, &row.body) || by(row.body.position) && !row.there {
                true
            } else if (rows.iter().enumerate()).any(|(n, o)| n != i && o.doors.contains(&held)) {
                false
            } else if let Some(next) = (0..rows.len()).find(|&n| {
                let o = &rows[n];
                n != i && o.doors.len() < DOORS && o.body.seeking && by(o.body.position)
            }) {
                // Whoever comes right after has it next.
                rows[next].doors.push(held);
                false
            } else {
                if !players.iter().any(|p| by(*p)) {
                    turned.insert(k, false);
                }
                true
            };
            if keeps {
                rows[i].doors.push(held);
            }
        }
    }
    for row in rows.iter_mut().filter(|r| waits(&r.body)) {
        let found = (0..leaves.len()).find(|&k| is(k, &row.body) && place(k).is_some());
        match found {
            Some(k) if leaves[k].value.toggle == 0 => {
                if turned.get(&k).copied().unwrap_or(leaves[k].value.open) {
                    continue;
                }
                turned.insert(k, true);
                let door = leaves[k].entity.to_bits();
                if !row.doors.contains(&door) && row.doors.len() < DOORS {
                    row.doors.push(door);
                }
            }
            Some(_) => {}
            // Its entity is streamed out: nobody sees it open. The door sets
            // its link again as it comes back.
            None => {
                let (mesh, link) = (row.body.nav as f64, row.body.link);
                crate::bind::nav::og_nav_set_link_open(world, mesh, link, true)?;
            }
        }
    }
    let Some(layout) = layout.filter(|_| !turned.is_empty()) else {
        return Ok(());
    };
    for (k, open) in turned {
        let mut bytes = kept.rows[k].bytes.clone();
        RowMut::new(layout, &mut bytes).set_bool("open", open);
        kept.write(ctx, layout, k, bytes)?;
    }
    kept.settle(ctx, layout, None)
}

/// `bytes`, an og.Resident, with what a step made of `p`.
fn written(
    layout: &Layout,
    known: &Known,
    mut bytes: Vec<u8>,
    p: &Person,
    zero: Vec3,
    with: u64,
    doors: &[u64],
) -> Vec<u8> {
    let mut out = RowMut::new(layout, &mut bytes);
    out.set_u64("spot", known.id(p.spot));
    out.set_u32("state", p.doing as u32);
    out.set_u32("reason", p.why as u32);
    out.set_u64("with", with);
    out.set_u32("place", p.slot);
    out.set_u32("entry", p.entry.wrapping_add(1));
    out.set_u32("untilTick", p.until);
    out.set_handles("doors", doors);
    out.set_u32("waitedTicks", p.waited);
    out.set_u64("refused", known.id(p.refused));
    out.set_bool("rounding", p.via.is_some());
    let via = p.via.map_or(Vec3::ZERO, |v| v - zero);
    out.set_vec3("via", via.to_array());
    bytes
}

fn run(
    ctx: &mut SystemContext<'_>,
    eng: &Engine,
    fields: &Fields,
    folk: &mut Folk,
) -> Result<(), String> {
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
    let kept = &mut folk.people;
    kept.read(ctx, &layout, None)?;
    if kept.rows.is_empty() {
        return Ok(());
    }
    let r = Reader::System(ctx);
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
    let bodies = bodies(ctx, fields, RESIDENT, kept).map_err(reason)?;
    let mut all: Vec<Row> = (kept.rows.iter().zip(bodies).enumerate())
        .filter_map(|(at, (row, body))| {
            Some(Row {
                at,
                entity: row.entity,
                body: body?,
                doors: row.value.doors.clone(),
                there: matches!(
                    row.value.state,
                    ResidentState::There | ResidentState::Talking
                ),
            })
        })
        .collect();
    doors(ctx, door.as_ref(), eng.id, &mut folk.doors, &mut all)?;
    let mut towns: BTreeMap<u64, Vec<Row>> = BTreeMap::new();
    for row in all {
        let town = kept.rows[row.at].value.town;
        towns.entry(town).or_default().push(row);
    }
    let mut wrote = false;
    for (h, rows) in towns {
        let Some(known) = known(eng, h) else {
            continue;
        };
        let index = |e: u64| {
            let of = |r: &Row| r.entity.index();
            let i = (rows.binary_search_by_key(&Entity::from_bits(e).index(), of)).ok()?;
            (rows[i].entity.to_bits() == e).then_some(i as u32)
        };
        let mut people: Vec<Person> = Vec::with_capacity(rows.len());
        for row in &rows {
            let own = &mut kept.rows[row.at];
            let (d, note) = (&own.value, &mut own.note);
            let with = index(d.with).unwrap_or(NONE);
            let mut p = match note.person {
                Some(p) if note.of == own.version => p,
                _ => {
                    let mut p = person(d, &known, row.body.position, zero);
                    if note.town == h {
                        p.memo = note.memo;
                    }
                    let id = if with == NONE { 0 } else { d.with };
                    let same = written(&layout, &known, own.bytes.clone(), &p, zero, id, &d.doors);
                    note.exact = same == own.bytes;
                    (note.of, note.person) = (own.version, Some(p));
                    p
                }
            };
            p.position = row.body.position + zero;
            // At a shut door, or where a way that does not lead there ends.
            let ended = row.body.status == STATUS_PARTIAL && row.body.remaining < 0.5;
            p.barred = row.body.status == STATUS_AT_DOOR || row.body.seeking && ended;
            p.reached = (row.body.seeking && row.body.status == STATUS_ARRIVED)
                .then_some(row.body.target + zero);
            p.with = with;
            p.attending = (d.attending != 0)
                .then(|| r.position(Entity::from_bits(d.attending)))
                .flatten()
                .map(|at| at + zero);
            people.push(p);
        }
        residents::step(&known.town, &mut people, &dangers, &now);
        for (row, p) in rows.iter().zip(&people) {
            let body = &row.body;
            // Who got only near goes on seeking, or og.nav would no longer
            // say that they have arrived.
            let near = |goal: Vec3| {
                let d = goal - p.position;
                Vec2::new(d.x, d.z).length() < residents::THERE
            };
            let there =
                matches!(p.doing, Doing::There | Doing::Talking) && p.goal.is_some_and(near);
            // Nobody stops in a doorway.
            let seeking = p.goal.is_some() && !there || body.status == STATUS_ON_LINK;
            let speed = p.speed * p.hurry;
            let target = p.via.or(p.goal).map_or(body.target, |goal| goal - zero);
            if (seeking, speed, target) != (body.seeking, body.speed, body.target) {
                let mut agent = ctx.get::<NavAgent>(row.entity).map_err(reason)?;
                (agent.seeking, agent.speed, agent.target) = (seeking, speed, target);
                ctx.set(row.entity, agent).map_err(reason)?;
            }
            let own = &mut kept.rows[row.at];
            // Standing still, one turns to what one faces.
            if let Some(face) = p.face.filter(|_| body.velocity.length_squared() < 0.04) {
                let as_is = (body.quaternion.to_array().map(f32::to_bits), face.to_bits());
                if own.note.faced != Some(as_is) {
                    let ahead = body.quaternion * Vec3::Z;
                    let yaw = og_core::math::atan2(ahead.x, ahead.z);
                    let most = TURN / now.hz.max(1.0);
                    let left = wrap_angle(face - yaw);
                    if left.abs() > 1e-3 {
                        let mut at = ctx.get::<Transform>(row.entity).map_err(reason)?;
                        at.quaternion =
                            quat_from_axis_angle(Vec3::Y, yaw + left.clamp(-most, most));
                        ctx.set(row.entity, at).map_err(reason)?;
                    } else {
                        own.note.faced = Some(as_is);
                    }
                }
            }
            (own.note.memo, own.note.town) = (p.memo, h);
            let with = (rows.get(p.with as usize)).map_or(0, |r| r.entity.to_bits());
            let said = |p: &Person| {
                (
                    (p.spot, p.slot, p.entry, p.until, p.waited, p.refused),
                    (p.doing, p.why, p.via),
                )
            };
            let before = own.note.person.as_mut().expect("read above");
            before.memo = p.memo;
            if own.note.exact
                && said(before) == said(p)
                && with == own.value.with
                && row.doors == own.value.doors
            {
                continue;
            }
            let bytes = written(
                &layout,
                &known,
                own.bytes.clone(),
                p,
                zero,
                with,
                &row.doors,
            );
            if bytes != own.bytes {
                kept.write(ctx, &layout, row.at, bytes)?;
                wrote = true;
            }
        }
    }
    if wrote {
        kept.settle(ctx, &layout, None)?;
    }
    Ok(())
}

/// Which clip a person is drawn in, walking or not, and how fast, by the
/// speed they mean to go at.
fn clip(
    l: &record::ResidentLook,
    d: &record::Resident,
    known: &Known,
    walks: bool,
    speed: f32,
) -> (u64, f32) {
    let or = |clip: u64, other: u64| if clip == 0 { other } else { clip };
    if walks {
        // Its feet at the pace it means to go: a crowd's clip keeps its
        // step only at one speed.
        return if speed > d.pace * 1.2 && l.run != 0 {
            (l.run, speed / l.run_speed.max(0.1))
        } else {
            (l.walk, speed / l.walk_speed.max(0.1))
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

/// Who is in which building, by its name, for its windows
/// (`crate::present::windows`): every one somebody lives or works in, and
/// every one somebody is in.
pub(crate) type Inside = BTreeMap<String, Vec<Indoors>>;

/// Someone in a building: their seed, and whether it is their home, where
/// they sleep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Indoors {
    pub seed: u64,
    pub home: bool,
}

/// [`Inside`] in `world` if it is another than when `seen` was its mark.
pub(crate) fn inside(
    world: &World,
    layout: &Layout,
    engine: u32,
    seen: &mut u64,
) -> Option<Inside> {
    use crate::host::codec::Rec;
    let rows = crate::present::extract::column_rows(world, layout);
    let slot = |key| crate::host::codec::Slot::of(layout, key);
    let ids = ["town", "home", "work", "spot", "seed"].map(slot);
    let state = slot("state");
    let mut mark = og_core::hash::StableHasher::new();
    let mut people = Vec::new();
    for (_, row) in rows.iter() {
        let ids = ids.each_ref().map(|s| row.uint(s).unwrap_or(0));
        let there = (row.text(&state))
            .and_then(|s| ResidentState::parse(&s).ok())
            .is_some_and(|s| matches!(s, ResidentState::There | ResidentState::Talking));
        ids.iter().for_each(|id| mark.write_u64(*id));
        mark.write_u64(u64::from(there));
        people.push((ids, there));
    }
    let mark = mark.finish();
    if std::mem::replace(seen, mark) == mark {
        return None;
    }
    let mut inside = Inside::new();
    let Ok(eng) = crate::engine::engine(engine) else {
        return Some(inside);
    };
    for ([town, home, work, spot, seed], there) in people {
        let Some(known) = known(&eng, town) else {
            continue;
        };
        let building = |id: u64| {
            let name = known.buildings.get(known.index(id) as usize);
            name.filter(|n| !n.is_empty())
        };
        for name in [home, work].into_iter().filter_map(building) {
            inside.entry(name.clone()).or_default();
        }
        if let Some(name) = building(spot).filter(|_| there) {
            let home = building(home) == Some(name);
            inside
                .entry(name.clone())
                .or_default()
                .push(Indoors { seed, home });
        }
    }
    Some(inside)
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

/// What og.residents.look keeps from tick to tick.
#[derive(Default)]
struct Drawn {
    looks: Kept<record::ResidentLook, Option<Seen>>,
    people: Kept<record::Resident>,
    crowds: Kept<record::CrowdAnimation>,
    models: Kept<record::Model>,
}

/// What someone who needed nothing was drawn by: the versions of their
/// rows, whether they walk and how fast they mean to, and whether a player
/// is near. By the same they need nothing again.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    rows: [u64; 4],
    walks: bool,
    speed: u32,
    near: bool,
}

fn draw(
    ctx: &mut SystemContext<'_>,
    eng: &Engine,
    fields: &Fields,
    kept: &mut Drawn,
) -> Result<(), String> {
    let (layouts, clips) = {
        let st = eng.state.borrow();
        let of = |name: &str| st.layouts.get(name).cloned();
        let all = [LOOK, RESIDENT, CROWD, MODEL].map(of);
        (all, st.anim.clone())
    };
    let [Some(looks), Some(residents), Some(crowds), Some(models)] = layouts else {
        return Ok(());
    };
    kept.looks.read(ctx, &looks, None)?;
    if kept.looks.rows.is_empty() {
        return Ok(());
    }
    kept.people.read(ctx, &residents, Some(LOOK))?;
    kept.crowds.read(ctx, &crowds, Some(LOOK))?;
    kept.models.read(ctx, &models, Some(LOOK))?;
    let time = ctx.time();
    let players = players(ctx, &Reader::System(ctx)).map_err(reason)?;
    let bodies = bodies(ctx, fields, LOOK, &kept.looks).map_err(reason)?;
    let (mut of_people, mut of_crowds, mut of_models) = (0, 0, 0);
    let mut wrote = false;
    for (i, body) in bodies.into_iter().enumerate() {
        let e = kept.looks.rows[i].entity;
        let (Some(resident), Some(crowd), Some(body)) = (
            kept.people.seek(&mut of_people, e),
            kept.crowds.seek(&mut of_crowds, e),
            body,
        ) else {
            continue;
        };
        let own = &kept.looks.rows[i];
        let l = &own.value;
        let model = (kept.models.seek(&mut of_models, e)).filter(|_| l.hidden_indoors);
        let (d, c) = (&resident.value, &crowd.value);
        let v = body.velocity;
        let reach = l.near + if l.whole { LINGER } else { 0.0 };
        let seen = Seen {
            rows: [
                own.version,
                resident.version,
                crowd.version,
                model.map_or(0, |m| m.version),
            ],
            walks: Vec2::new(v.x, v.z).length() > WALKING,
            speed: body.speed.to_bits(),
            near: l.near > 0.0 && players.iter().any(|p| p.distance(body.position) < reach),
        };
        if own.note == Some(seen) {
            continue;
        }
        let Some(known) = known(eng, d.town) else {
            continue;
        };
        let mut rests = true;
        let (clip, speed) = clip(l, d, &known, seen.walks, body.speed);

        let inside = l.hidden_indoors
            && d.doors.is_empty()
            && matches!(d.state, ResidentState::There | ResidentState::Talking)
            && known.indoors.get(known.index(d.spot) as usize) == Some(&true);
        if let Some(model) = model.filter(|m| m.value.visible == inside) {
            let mut bytes = model.bytes.clone();
            RowMut::new(&models, &mut bytes).set_bool("visible", !inside);
            let id = ctx.id_by_name(&models.schema).map_err(reason)?;
            ctx.set_bytes(e, id, &bytes).map_err(reason)?;
            rests = false;
        }

        // The crowd's own time in the clip, as extraction has it.
        let seed = if c.seed == 0 {
            u64::from(e.index())
        } else {
            u64::from(c.seed)
        };
        let person = Individual::of(seed, c.variation);
        let length = |clip: u64| {
            let asset = clips.as_ref().and_then(|a| a.clip(clip));
            asset.map_or(0.0, |a| f64::from(a.duration))
        };
        let of_crowd = |clip: u64, offset: f32, speed: f32| {
            let long = length(clip);
            let t = f64::from(offset)
                + time.elapsed() * f64::from(speed * person.pace)
                + f64::from(person.phase) * long;
            if long > 0.0 { t.rem_euclid(long) } else { 0.0 }
        };
        // Who does not show need not be whole, and a makeup's body is the
        // crowd's alone to draw.
        let near = seen.near && !inside && c.makeup == 0 && c.skeleton != 0;
        let own_speed = speed / person.scale.y;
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
                )
                .map_err(reason)?;
                ctx.insert(
                    e,
                    AnimationPlayer {
                        clip: c.clip,
                        time: of_crowd(c.clip, c.offset, c.speed) as f32,
                        speed: own_speed,
                        fade: c.fade,
                        ..AnimationPlayer::default()
                    },
                )
                .map_err(reason)?;
            }
            (true, true) => {
                // Its player is the game's to write as well.
                rests = false;
                if let Some(was) = ctx.try_get::<AnimationPlayer>(e).map_err(reason)? {
                    let mut p = was;
                    (p.clip, p.speed) = (clip, own_speed);
                    if p != was {
                        ctx.set(e, p).map_err(reason)?;
                    }
                }
            }
            (true, false) => {
                if let Some(p) =
                    (ctx.try_get::<AnimationPlayer>(e).map_err(reason)?).filter(|p| p.clip == clip)
                {
                    let long = length(clip);
                    let behind = f64::from(p.time) - of_crowd(clip, 0.0, speed);
                    offset = if long > 0.0 {
                        behind.rem_euclid(long) as f32
                    } else {
                        0.0
                    };
                }
                ctx.remove::<Skeleton>(e).map_err(reason)?;
                ctx.remove::<AnimationPlayer>(e).map_err(reason)?;
            }
            (false, false) => {}
        }
        // (The tick it becomes whole its player has the clip it was in.)
        if clip != c.clip || speed != c.speed || offset != c.offset {
            let mut bytes = crowd.bytes.clone();
            let mut out = RowMut::new(&crowds, &mut bytes);
            out.set_u64("clip", clip);
            out.set_f32("speed", speed);
            out.set_f32("offset", offset);
            let id = ctx.id_by_name(&crowds.schema).map_err(reason)?;
            ctx.set_bytes(e, id, &bytes).map_err(reason)?;
            rests = false;
        }
        if near != l.whole {
            let mut bytes = own.bytes.clone();
            RowMut::new(&looks, &mut bytes).set_bool("whole", near);
            kept.looks.write(ctx, &looks, i, bytes)?;
            (wrote, rests) = (true, false);
        }
        kept.looks.rows[i].note = rests.then_some(seen);
    }
    if wrote {
        kept.looks.settle(ctx, &looks, None)?;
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
        buildings: Vec::new(),
    };
    for path in &d.spots {
        for (id, s) in crate::bind::table::typed_rows::<record::Spot>(&eng, path, "og.Spot")? {
            if NOT_THEIRS.contains(&s.kind.as_str()) {
                continue;
            }
            all.by_id.insert(id, all.town.spots.len() as u32);
            all.seats.push(s.r#use == "sit");
            all.indoors.push(!s.building.is_empty());
            all.buildings.push(s.building);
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
