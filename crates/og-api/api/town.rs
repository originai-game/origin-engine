//! The people of a town: who lives and works where, and what each does through the day. og.town.open knows a town by its og.Spot rows, og.town.residents gives everyone a bed and a job, and an og.Resident on an og.NavAgent then lives there: works, eats, meets others and talks to them, goes home at night, comes in from the rain and runs from an og.Danger. The hour is og.DayNight's. The same start gives the same town, on every host and after a save.
#![og::module(town, split(nav), core(Town, TownDesc, TimetableDesc, Resident, ResidentLook, Danger, open, close, residents))]

/// A town its residents know: its spots and its timetables.
#[og::handle]
pub struct Town;

/// A Town handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = Town)]
pub struct Town;

/// From an hour of the day on, one is at a spot of a kind.
#[og::desc]
pub struct TimetableEntry {
    /// The hour, 0 to 24. Everyone keeps it up to 24 minutes early or late, and sets out for `work` and `home` in time to be there.
    #[og::min(0)]
    #[og::max(24)]
    pub at: f32,
    /// The kind of spot (Spot.kind): `home` and `work` are one's own; of any other, such as `eat`, the nearest with room.
    pub kind: String,
    /// The share of days it happens; on the others what was before goes on.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub chance: f32,
}

/// The day of everyone who works at a spot of one role.
#[og::desc]
pub struct TimetableDesc {
    /// The Spot.role of their work, such as `smith`; empty: everyone no other timetable is for.
    pub role: String,
    /// What they do from which hour on; the last goes on past midnight.
    pub entries: List<TimetableEntry>,
}

/// What og.town.open knows a town by.
#[og::desc]
pub struct TownDesc {
    /// Tables of og.Spot, by their paths: a place's own (`base/town#spots`) or a file.table with `record: "og.Spot"`. Their scene stands at the world's origin. Spots of the kinds `start`, `respawn` and `spawn` are left out.
    pub spots: List<String>,
    /// Days of its own for a role, `{ role: "watchman", entries: [{ at: 5, kind: "home" }, { at: 21, kind: "work" }] }`, or for everyone (no role). Left out: work from half past seven, a meal at noon, for some the square or an inn in the evening, home by ten.
    pub timetables: List<TimetableDesc>,
}

/// How many og.town.residents settles.
#[og::desc]
pub struct ResidentsDesc {
    /// How many; 0: as many as there are beds.
    pub count: u32,
    /// Which people.
    #[og::default(1)]
    pub seed: u32,
}

/// Someone to spawn.
pub struct ResidentStart {
    /// Where they are at this hour.
    #[og::unit(m)]
    pub position: Vector3,
    /// Which way they face (+Z forward).
    pub quaternion: Quaternion,
    /// Resident.home.
    pub home: TableRow,
    /// Resident.work; 0: none is left for them.
    pub work: TableRow,
    /// The Spot.role of their work, to dress them by; empty without one.
    pub role: String,
    /// Resident.seed, and a seed for their looks (CrowdAnimation.seed).
    pub seed: u32,
    /// Resident.pace.
    #[og::unit(mps)]
    pub pace: f32,
}

/// What a resident is doing: Resident.state.
pub enum ResidentState {
    /// Nothing: there is nowhere to go.
    idle,
    /// On the way to `spot`.
    going,
    /// At `spot`, about its business.
    there,
    /// At `spot`, talking to `with`.
    talking,
    /// Standing for `attending`.
    attending,
}

/// A ResidentState field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ResidentState)]
pub struct ResidentState;

/// Why a resident goes where they go: Resident.reason.
pub enum ResidentReason {
    /// The timetable.
    routine,
    /// Out of the rain.
    rain,
    /// Away from an og.Danger.
    danger,
    /// Resident.sent.
    sent,
}

/// A ResidentReason field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ResidentReason)]
pub struct ResidentReason;

/// Lives in a town: follows its timetable from spot to spot, on an entity with an og.NavAgent, whose target, seeking and speed it writes. Rain (og.Weather) sends them from a spot in the open to the nearest `sheltered` one, an og.Danger nearby away from it; both let them go on after. Two who stand near each other at a spot talk now and then, facing each other. Before each lane of og.traffic they stand while a car is too near to stop (NavAgent.heldUntil), cars stop for who crosses, and one that stands in the way they walk round; put a spot people stand at a few metres from where streets are crossed.
/// With og.NavFilter.opensDoors they open a shut og.Door on their way and shut it behind them, but not one that stood open, nor on a player in the doorway; og.systems.interact turns its leaf and opens its link. They know a door by its `mesh` and `link`: a file.place's has both, on a file.district's or file.buildings' the game writes `mesh` once it has loaded the navmesh. One that follows a `toggle` they cannot open: after 10 s before it they give up (`refused`); og.NavFilter.opensDoors says how to have them go another way.
/// It is the same person near and far, awake or asleep, seen or not: only how they are drawn changes (og.ResidentLook). To talk to one, set `attending` to the player: they stop, turn to them and wait; set it to 0 and they go on with their day.
#[doc = r#"```ts
import { og, type Entity, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

/** Everyone a town has beds for, on a navmesh of it. */
export function spawnTown(world: World): Entity[] {
  const town = must(og.town.open(world, { spots: ["base/tables/town"] })), nav = must(og.nav.load(world, "base/nav/town"));
  const look = must(og.load.animation(world, "base/models/villager")), model = must(og.load.gltf(world, "base/models/villager"));
  const clip = (name: string) => must(og.anim.clip(look, name)).clip;
  return must(og.town.residents(world, town)).map((who, i) => {
    const e = must(world.spawn({ name: `resident/${i}`, position: who.position, quaternion: who.quaternion }));
    must(world.insert(e, og.NavAgent, { nav, faceMovement: true }));
    must(world.insert(e, og.NavFilter, { opensDoors: true }));
    must(world.insert(e, og.Resident, { town, home: who.home, work: who.work, seed: who.seed, pace: who.pace }));
    must(world.insert(e, og.Model, { asset: model }));
    must(world.insert(e, og.CrowdAnimation, { skeleton: look.skeleton, seed: who.seed, fade: 0.25 }));
    must(world.insert(e, og.ResidentLook, { idle: clip("idle"), walk: clip("walk"), talk: clip("talk") }));
    return e;
  });
}
```"#]
#[og::aliases("NPC schedule, daily routine, villager AI, townspeople, citizens, living world, NPC life simulation, day and night routine, NPC opens doors, go to work, go home at night, shopkeeper hours, crowd with jobs, Radiant AI")]
#[og::component]
pub struct Resident {
    /// The town (og.town.open); 0: they stay where they are.
    pub town: Town,
    /// Their own bed, a row of the town's spots.
    pub home: TableRow,
    /// Their own workplace; 0: they are about town instead.
    pub work: TableRow,
    /// Which person: how punctual they are, which inn they like, what rain they mind.
    pub seed: u32,
    /// How fast they walk.
    #[og::default(1.35)]
    #[og::min(0.1)]
    #[og::max(10)]
    #[og::unit(mps)]
    #[og::tunable]
    pub pace: f32,
    /// The game sends them to this spot, whatever the hour and the weather; 0: they go by themselves.
    pub sent: TableRow,
    /// They stand still and face this entity while it is set, as in a conversation; only danger is stronger.
    pub attending: Entity,
    /// Written: the spot they are at or on the way to; 0 none.
    #[og::readonly]
    pub spot: TableRow,
    /// Written: what they are doing.
    #[og::readonly]
    pub state: ResidentState,
    /// Written: why they go there.
    #[og::readonly]
    pub reason: ResidentReason,
    /// Written: whom they talk to; 0 nobody.
    #[og::readonly]
    pub with: Entity,
    /// Written: which of the spot's places is theirs.
    #[og::readonly]
    pub place: u32,
    /// Written: the timetable's entry they follow, counted over all days from 1; 0 none yet.
    #[og::readonly]
    pub entry: u32,
    /// Written: the tick a talk, the pause after it or a fright is over.
    #[og::unit(ticks)]
    #[og::readonly]
    pub untilTick: u32,
    /// Written: the og.Doors they opened and have not shut yet.
    #[og::readonly]
    pub doors: List<Entity, 4>,
    /// Written: how long they have waited at a shut door, wearing off as they walk.
    #[og::unit(ticks)]
    #[og::readonly]
    pub waitedTicks: u32,
    /// Written: the spot they gave up on after 10 s at a door that stayed shut or where the navmesh ends short of it, until the hour or `reason` changes; 0 none. They go home instead, and stay where they are when that is it.
    #[og::readonly]
    pub refused: TableRow,
    /// Written by og.traffic: they go to `via` first, round a car that stands in their way.
    #[og::readonly]
    pub rounding: bool,
    /// Written by og.traffic: where that is.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub via: Vector3,
}

/// Draws an og.Resident by what they do, on an entity with an og.Model and an og.CrowdAnimation: far away one of the crowd, posed on the GPU for next to nothing, and within `near` of an og.CharacterController a whole person with an og.Skeleton and an og.AnimationPlayer, whose joints, face and hands the game can use. It is the same person at the same moment of the same step either way: height, build and shade are og.CrowdAnimation's by its seed. It writes the clip and speed of both.
#[og::aliases("NPC level of detail, crowd to full character, animation LOD, near and far villagers, swap crowd for skeleton")]
#[og::component]
pub struct ResidentLook {
    /// Standing.
    pub idle: ClipAsset,
    /// Walking; `walkSpeed` is the pace its feet go at.
    pub walk: ClipAsset,
    /// Hurrying from rain or danger; 0: `walk`, faster.
    pub run: ClipAsset,
    /// Talking; 0: `idle`, as for each below.
    pub talk: ClipAsset,
    /// At a spot whose `use` is `sit`.
    pub sit: ClipAsset,
    /// At work.
    pub work: ClipAsset,
    /// The ground `walk` covers in a second at speed 1.
    #[og::default(1.35)]
    #[og::min(0.1)]
    #[og::unit(mps)]
    pub walkSpeed: f32,
    /// The ground `run` covers in a second at speed 1.
    #[og::default(3.5)]
    #[og::min(0.1)]
    #[og::unit(mps)]
    pub runSpeed: f32,
    /// Nearer than this they are a whole person, unless hidden indoors; 0 never.
    #[og::default(12)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub near: f32,
    /// Not drawn while at a spot of a building (Spot.building), once the door they came in by is shut: for houses with nothing inside. Put such a spot a step behind the door, 1.3 m in, for them to be seen going in.
    pub hiddenIndoors: bool,
    /// Written: whether they are a whole person now.
    #[og::readonly]
    pub whole: bool,
}

/// Something residents run from while it is there: a fire, a monster, a shot just fired. Those within `radius` leave for home, or for the nearest spot away from it, and stay away for 20 s after.
#[og::aliases("flee, panic, scare civilians, frighten NPCs, alarm, crowd runs away")]
#[og::component]
pub struct Danger {
    /// How far it frightens.
    #[og::default(15)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
}

/// Know a town by its spots, loading their tables. An asset like a path, not world state. Free it with og.town.close.
#[og::returns("Refused for a table that is not of og.Spot rows or not there, for a town without a spot, and for a timetable without entries.")]
pub fn open(
    /// The world.
    world: World,
    /// Its spots and timetables.
    desc: TownDesc,
) -> Result<Town> {
}

/// Free a town og.town.open made. Call it between ticks, after despawning its residents.
#[og::returns("Refused for a town og.town.open did not make or that was closed, inside a system, and while an og.Resident names it.")]
pub fn close(
    /// The world.
    world: World,
    /// The town.
    town: Town,
) -> Result<Void> {
}

/// People for a town, each with a bed and, while there are any, a job not far from it, where they are at this hour: spawn one for each and give it an og.Resident.
#[og::aliases("populate a town, spawn villagers, assign homes and jobs")]
#[og::returns("At most `count`, fewer when the beds run out. Refused for an unknown town.")]
pub fn residents(
    /// The world.
    world: World,
    /// The town.
    town: Town,
    /// How many, and which.
    #[og::optional]
    desc: ResidentsDesc,
) -> Result<List<ResidentStart>> {
}
