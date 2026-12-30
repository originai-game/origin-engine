//! Road traffic: cars that drive themselves along a town's streets. og.traffic.roads lays the lanes of a list of streets, of a file.district or of a terrain's roads, and every og.Driver on them follows the car ahead, slows for bends, waits its turn at a junction and stops for whoever is in its way. The same start gives the same traffic, on every host and after a save.
#![og::module(traffic, split(nav), core(Roads, TrafficRoadsDesc, Street, Driver, roads, starts))]

/// The lanes of a town's streets.
#[og::handle]
pub struct Roads;

/// A Roads handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = Roads)]
pub struct Roads;

/// One street: a lane each way along its centre line.
#[og::desc]
pub struct Street {
    /// Its centre line, on the road's surface: at least 2 points.
    pub points: List<Vector3>,
    /// Its roadway's width, both lanes and no pavement.
    #[og::default(7)]
    #[og::min(3)]
    #[og::unit(m)]
    pub width: f32,
    /// How fast it is driven. Bends take their own share off it.
    #[og::default(11)]
    #[og::min(1)]
    #[og::unit(mps)]
    pub speed: f32,
}

/// What og.traffic.roads lays lanes along.
#[og::desc]
pub struct TrafficRoadsDesc {
    /// The streets, in world places. They meet where their lines cross and where one ends on another; one 3 m above another (a bridge) passes it.
    pub streets: List<Street>,
    /// Content whose own streets join them, by its path, loaded before: a file.district's, or the roads a terrain's generation laid. Its scene stands at the world's origin.
    pub content: List<String>,
    /// How fast `content`'s streets are driven.
    #[og::default(11)]
    #[og::min(1)]
    #[og::unit(mps)]
    pub speed: f32,
    /// Traffic keeps left.
    pub left: bool,
}

/// Where a car can start.
pub struct DriverStart {
    /// On its lane.
    #[og::unit(m)]
    pub position: Vector3,
    /// Facing the way its lane goes (+Z forward).
    pub quaternion: Quaternion,
}

/// What a driver is doing: Driver.state.
pub enum DriverState {
    /// Going at its own speed, or gathering it.
    driving,
    /// Held up by the car ahead.
    following,
    /// Before a junction, for others to cross.
    yielding,
    /// Someone or something stands or walks in its way.
    blocked,
    /// At its destination.
    arrived,
}

/// A DriverState field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = DriverState)]
pub struct DriverState;

/// Drives its entity along og.traffic.roads: a car, a bus, a cart, its +Z forward. It starts on the lane nearest where the entity stands, going the way it faces, and wanders the town, or goes to `destination`. It keeps its distance behind the car ahead, takes bends slower, crosses a junction in the order cars came to it, and stops for every og.NavAgent, og.CharacterController and og.Vehicle in its way. An og.Resident looks before crossing its street: they wait before its lane while it is too near to stop, and it brakes for them when it is not. Moving its og.Transform elsewhere sets it down there.
/// Without a body it moves its og.Transform. With an og.RigidBody it carries the body along, and with an og.Vehicle on it too, near a player (`solidWithin`), it drives that car by its pedals and wheel: a car that can be hit, pushed and blocked close by, and costs next to nothing far away, the same car throughout (og.physics.vehicleWheels turns its wheels either way).
#[doc = r#"```ts
import { og, type Entity, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

/** Twenty cars on two crossing streets. */
export function spawnTraffic(world: World): Entity[] {
  const roads = must(og.traffic.roads(world, { streets: [
    { points: [{ x: -90, y: 0, z: 0 }, { x: 90, y: 0, z: 0 }] },
    { points: [{ x: 0, y: 0, z: -90 }, { x: 0, y: 0, z: 90 }] },
  ] }));
  return must(og.traffic.starts(world, roads, { count: 20 })).map((at, i) => {
    const car = must(world.spawn({ name: `traffic/${i}`, position: at.position, quaternion: at.quaternion }));
    must(world.insert(car, og.Driver, { roads, pace: 0.9 + 0.02 * (i % 10) }));
    return car;
  });
}
```"#]
#[og::aliases("traffic, city traffic, car AI, NPC cars, self-driving car, autopilot, bus route, taxi, drive along the road, lanes, intersection, crossroads, give way, stop for pedestrians")]
#[og::component]
pub struct Driver {
    /// The lanes it drives on (og.traffic.roads); 0: it stands still.
    pub roads: Roads,
    /// Its speed as a share of the street's: a hurried driver above 1, a cart far below.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(3)]
    #[og::tunable]
    pub pace: f32,
    /// Its length, bumper to bumper, about the entity's place.
    #[og::default(4.5)]
    #[og::min(0.5)]
    #[og::unit(m)]
    pub length: f32,
    /// Its width.
    #[og::default(1.8)]
    #[og::min(0.3)]
    #[og::unit(m)]
    pub width: f32,
    /// How high the entity's place is above the road, for one without an og.Vehicle; that one stands on its wheels.
    #[og::unit(m)]
    pub height: f32,
    /// Where it goes while `travelling`: the place on a lane nearest here, by the shortest way. It stops there with the state `arrived`.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub destination: Vector3,
    /// Goes to `destination`; otherwise it wanders, straight on twice as often as round a corner.
    pub travelling: bool,
    /// Which ways it takes as it wanders; 0: by where it starts.
    pub seed: u32,
    /// With an og.RigidBody and an og.Vehicle: it is a solid, driven car within this distance of an og.CharacterController or an og.Vehicle no og.Driver drives, and glides along its lane beyond, and round a bend tighter than its wheels steer (og.Vehicle.wheelBase, maxSteer), such as where a street's end turns it back. Two solid cars pass only where the road is wide enough for both: on a track of one car's width keep them gliding. 0 never.
    #[og::default(40)]
    #[og::min(0)]
    #[og::unit(m)]
    pub solidWithin: f32,
    /// Written: what it is doing.
    #[og::readonly]
    pub state: DriverState,
    /// Written: how fast it goes.
    #[og::unit(mps)]
    #[og::readonly]
    pub speed: f32,
    /// Written: the lane it is on, counted from 1; 0 none yet.
    #[og::readonly]
    pub lane: u32,
    /// Written: the lane its tail may still be on; 0 none.
    #[og::readonly]
    pub from: u32,
    /// Written: the lane it takes next; 0 not chosen.
    #[og::readonly]
    pub to: u32,
    /// Written: how far along its lane it is.
    #[og::unit(m)]
    #[og::readonly]
    pub along: f32,
    /// Written: the way across the junction is its own.
    #[og::readonly]
    pub crossing: bool,
    /// Written: the ticks it has waited for that.
    #[og::unit(ticks)]
    #[og::readonly]
    pub waitedTicks: u32,
    /// Written: how many junctions it has chosen a way at.
    #[og::readonly]
    pub turns: u32,
    /// Written: the metres it has gone.
    #[og::unit(m)]
    #[og::readonly]
    pub travelled: f32,
    /// Written: how far off its place on the lane it is, as a car that was pushed.
    #[og::unit(m)]
    #[og::readonly]
    #[og::worldspace(none)]
    pub offset: Vector3,
}

/// Lay the lanes along streets: one each way, and the ways across every junction; a dead end turns back. An asset like a path, not world state. Free it with og.traffic.destroy.
#[og::aliases("road network, street graph, lane graph, city roads")]
#[og::returns("Refused without a street of two points, for a place that is not finite and for content without streets.")]
pub fn roads(
    /// The world.
    world: World,
    /// The streets, or what has them, and the side traffic keeps to.
    desc: TrafficRoadsDesc,
) -> Result<Roads> {
}

/// Free lanes og.traffic.roads laid. Call it between ticks, after despawning the drivers on them.
#[og::returns("Refused for lanes og.traffic.roads did not lay or that were freed, inside a system, and while an og.Driver names them.")]
pub fn destroy(
    /// The world.
    world: World,
    /// The lanes.
    roads: Roads,
) -> Result<Void> {
}

/// How og.traffic.starts spreads cars.
#[og::desc]
pub struct DriverStartsDesc {
    /// How many.
    #[og::default(20)]
    pub count: u32,
    /// Which places.
    #[og::default(1)]
    pub seed: u32,
    /// The least room each has along its lane.
    #[og::default(12)]
    #[og::min(1)]
    #[og::unit(m)]
    pub apart: f32,
}

/// Places for cars to start, spread over the streets by a seed: spawn one at each and give it an og.Driver.
#[og::aliases("spawn traffic, populate streets, fill the roads with cars")]
#[og::returns("At most `count`, fewer when the streets are full. Refused for unknown lanes.")]
pub fn starts(
    /// The world.
    world: World,
    /// The lanes.
    roads: Roads,
    /// How many, by which seed, how far apart.
    #[og::optional]
    desc: DriverStartsDesc,
) -> Result<List<DriverStart>> {
}
