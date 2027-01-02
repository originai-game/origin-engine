//! The records og.systems.swim carries out: an og.Swimmer treads water where it stays and crawls where it goes, by recorded clips, afloat by its og.Buoyancy and moved by its og.CharacterController.
#![og::module(swim, core(Swimmer))]

/// What an og.Swimmer is doing.
pub enum SwimState {
    /// Nothing: it is out of the water, or stands in it.
    none,
    /// It treads water.
    tread,
    /// It crawls.
    swim,
}

/// A SwimState field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SwimState)]
pub struct SwimState;

/// A person, player or enemy, that swims. Put it beside the og.CharacterController and list og.systems.swim after your own systems and og.systems.climb: `systems: [...yours, ...og.systems.climb, ...og.systems.swim, ...og.systems.reaction]`. Water is any og.Water, og.WaterSurface or og.WaterLine. Where it is deeper than the shoulders the person floats, treads water and crawls; where it can stand it walks. The game goes on setting og.CharacterController.move as on land: its level part is where it swims, og.CharacterController.waterSpeed how fast, and its up part dives and comes up; without it whoever is under comes up by itself. The system keeps og.Buoyancy.waterDensity so that the head stays out, and adds the og.Buoyancy if there is none.
/// A river's current and a sea's waves carry the swimmer along. An og.NavAgent with `drive: false`, its way handed to `move` as on land, swims where its navmesh has a floor at the depth a swimmer's feet hang, 0.85 of its height under the surface: give og.nav.bakeTriangles that floor beside the level's triangles. Without it an agent goes by the bed, and only where that is less than 3 m down. Out over a sheer bank it needs an og.nav.setLink with `game: true` and an og.Climber.
/// An og.Climber climbs out over an edge within its reach. An og.Reaction shows blows in the water too, but only death takes a swimmer down. The same ticks give the same strokes.
/// Install the clips with `og apply --ops '[{"op":"installPack","kind":"anim","pack":"everyday"}]'`. A whole game: WASD walks down a slope into a pool and swims, Space comes up, C dives.
#[doc = r#"```ts
// content/person.ts
import { file } from '@origingame/engine/author';
export default file.model({ kind: 'geometry', desc: { items: [
  { name: 'cloth', input: { kind: 'material', desc: { color: [0.2, 0.3, 0.45], roughness: 0.8 } } },
  { name: 'person', input: { kind: 'human', desc: { height: 1.75, suit: {}, materials: { suit: 'cloth' } } } },
] } });

// src/main.ts
import { defineSystem, og, quat, type Result } from '@origingame/engine';

const must = <T>(r: Result<T>): T => { if (!r.ok) throw Error(r.reason); return r.value; };

const drive = defineSystem('Drive', {
  reads: [og.Input], writes: [og.Transform, og.AnimationGraph, og.Skeleton, og.CharacterController],
}, (_, time, w) => {
  const motor = w.find('motor')!, actor = w.find('person')!;
  const down = (name: string) => Number(og.input.action(w, name)?.down === true);
  const x = down('left') - down('right'), z = down('forward') - down('back'), pace = 1.6 / (Math.hypot(x, z) || 1);
  const { heading, velocity } = must(og.anim.travel(w, actor, {
    heading: og.transform.heading(must(w.get(motor, og.Transform)).quaternion), velocity: { x: x * pace, y: 0, z: z * pace }, dt: time.scaledDt,
  }));
  must(w.set(motor, og.Transform, { quaternion: og.transform.fromHeading(heading) }));
  // On land the up part does nothing.
  must(w.set(motor, og.CharacterController, { move: { ...velocity, y: (down('up') - down('dive')) * 1.4 } }));
});

const follow = defineSystem('Follow', { phase: 'late', reads: [og.Transform], writes: [og.Camera] }, (_, _time, w) => {
  const { x, y, z } = must(w.get(w.find('motor')!, og.Transform)).position, camera = must(w.resource(og.Camera));
  camera.position = { x: x - 3.5, y: y + 2.6, z: z - 3.5 };
  camera.quaternion = og.transform.lookAt(camera.position, { x, y: y + 1.2, z });
});

export default og.game({ tick: 60, seed: 1, systems: [drive, ...og.systems.swim, follow], start(w) {
  for (const [name, control] of Object.entries({
    forward: 'KeyW', back: 'KeyS', left: 'KeyA', right: 'KeyD', up: 'Space', dive: 'KeyC',
  })) must(og.input.defineAction(w, { name, bindings: [{ control }] }));
  const material = must(og.render.standardMaterial(w, { color: { r: 0.5, g: 0.48, b: 0.45 } }));
  const box = (y: number, z: number, height: number, depth: number, slope = 0) => {
    const e = must(w.spawn({ position: { x: 0, y, z }, quaternion: quat.fromEuler({ x: slope, y: 0, z: 0 }) }));
    must(w.insert(e, og.Collider, { shape: 'box', size: { x: 20, y: height, z: depth } }));
    must(w.insert(e, og.Mesh, { geometry: must(og.render.boxGeometry(w, { width: 20, height, depth })), material }));
  };
  // The shore, the slope down from it, the floor and the far side.
  box(-0.25, -3, 0.5, 10);
  box(-1.97, 7.15, 0.5, 11.2, 0.32);
  box(-3.75, 21, 0.5, 20);
  box(-1.5, 30, 5, 1);
  const pool = must(w.spawn({ position: { x: 0, y: -0.3, z: 16 } }));
  must(w.insert(pool, og.Water, { depth: 4 }));
  must(w.insert(pool, og.Lake, { size: { x: 20, y: 28 } }));
  const sun = must(w.spawn({ quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.5, y: -0.85, z: 0.6 }) }));
  must(w.insert(sun, og.DirectionalLight, { intensity: 2, castShadow: true }));
  const motor = must(w.spawn({ name: 'motor' }));
  const actor = must(w.instantiate(must(og.load.gltf(w, 'base/person')), { name: 'person', parent: motor }));
  const { skeleton } = must(og.load.animation(w, 'base/person'));
  must(w.insert(motor, og.Collider, { shape: 'capsule', radius: 0.3, height: 1.15, offset: { x: 0, y: 0.88, z: 0 } }));
  must(w.insert(motor, og.CharacterController, { waterSpeed: 0.7 }));
  must(w.insert(motor, og.Swimmer, { body: actor }));
  must(w.insert(actor, og.Skeleton, { asset: skeleton }));
  const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: skeleton }));
  must(w.insert(actor, og.AnimationGraph, { asset: must(og.anim.graph(w, og.anim.stride({
    still: clip('walk#still'), start: clip('walk#start'), walk: clip('walk#walk'), run: clip('run#run'),
    stop: clip('walk#stop'), turnLeft: clip('walk#turnLeft'), turnRight: clip('walk#turnRight'),
  }))) }));
} });
```"#]
#[og::aliases(
    "swim, swimming, swimmer, tread water, treading water, crawl stroke, front crawl, freestyle, dive, diving, underwater movement, water locomotion, float in water"
)]
#[og::component]
pub struct Swimmer {
    /// The entity with the og.Skeleton, a child of this one; 0 is this one. Only a child is pointed up and down as it dives.
    pub body: Entity,
    /// How fast its strokes are against how fast it goes: 1 is as recorded.
    #[og::default(1)]
    #[og::min(0.25)]
    #[og::max(4)]
    #[og::tunable]
    pub speed: f32,
    /// Written: what it is doing.
    #[og::readonly]
    pub state: SwimState,
    /// Written: its head is under the surface: for breath and the sound of it.
    #[og::readonly]
    pub under: bool,
    /// Written: seconds into the stroke.
    #[og::unit(s)]
    #[og::readonly]
    pub time: f32,
}

/// Written by og.systems.swim beside an og.Swimmer: what the water has taken from the body until it stands again. Removing the og.Swimmer half way gives it back.
#[og::component]
pub struct Swimming {
    /// The entity whose og.Skeleton it moves.
    #[og::weak]
    #[og::readonly]
    pub body: Entity,
    /// The water has the body: what follows is what it was before.
    #[og::readonly]
    pub taken: bool,
    /// How high the surface stood at its last tick (world y), without the waves things raise.
    #[og::unit(m)]
    #[og::readonly]
    pub surface: f32,
    /// How high the waves things raise stand there: it follows them a little behind, for it raises them itself.
    #[og::unit(m)]
    #[og::readonly]
    pub raised: f32,
    /// How long it has treaded water or crawled: one change ends before the next begins.
    #[og::unit(s)]
    #[og::readonly]
    pub since: f32,
    /// Its og.CharacterController.footLock.
    #[og::readonly]
    pub footLock: bool,
    /// Its body's place in it.
    #[og::unit(m)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub position: Vector3,
    /// How its body is turned in it.
    #[og::readonly]
    pub quaternion: Quaternion,
    /// How far up it points, from level.
    #[og::unit(rad)]
    #[og::readonly]
    pub tilt: f32,
}
