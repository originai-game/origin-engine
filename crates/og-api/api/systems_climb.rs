//! The records og.systems.climb carries out: an og.Climber vaults low walls, climbs onto ledges and goes up and down an og.Ladder, by recorded clips, with its hands and feet held to the real edges and rungs. Walls and ledges are found from their colliders and need no mark.
#![og::module(climb, core(Climber, Ladder))]

/// What an og.Climber is doing.
pub enum ClimbMove {
    /// Nothing: the game moves it.
    none,
    /// Over a low wall, a hand and a foot on its top.
    vault,
    /// Onto a ledge by its hands.
    climb,
    /// On an og.Ladder.
    ladder,
}

/// A ClimbMove field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ClimbMove)]
pub struct ClimbMove;

/// A person, player or enemy, that vaults, climbs and uses ladders. Put it beside the og.CharacterController and list og.systems.climb after your own systems: `systems: [...yours, ...og.systems.climb]`. While `climb` is true it looks ahead of the entity's +Z for a wall within `reach`. One up to `vaultHeight` and `vaultDepth` with ground behind it is vaulted, a ledge up to `maxHeight` with room to stand is climbed, and an og.Ladder is taken at its foot, or from its top with `along` below 0. Nothing starts where the body would not fit. From then until `move` is none again the system moves the entity and its clip, whatever the game writes to both; the walk goes on under it.
/// Install the clips with `og apply --ops '[{"op":"installPack","kind":"anim","pack":"everyday"}]'`. A whole game: WASD walks, Shift runs, Space climbs. To jump as well, take the controller of `og api show AnimationGraph`: where there is something to climb, the system drops the jump of that tick.
#[doc = r#"```ts
// content/person.ts
import { file } from '@origingame/engine/author';
export default file.model({ kind: 'geometry', desc: { items: [
  { name: 'cloth', input: { kind: 'material', desc: { color: [0.2, 0.3, 0.45], roughness: 0.8 } } },
  { name: 'person', input: { kind: 'human', desc: { height: 1.75, suit: {}, materials: { suit: 'cloth' } } } },
] } });

// src/main.ts
import { defineSystem, og, type Result } from '@origingame/engine';

const must = <T>(r: Result<T>): T => { if (!r.ok) throw Error(r.reason); return r.value; };

const drive = defineSystem('Drive', {
  reads: [og.Input], writes: [og.Transform, og.AnimationGraph, og.Skeleton, og.CharacterController, og.Climber],
}, (_, time, w) => {
  const motor = w.find('motor')!, actor = w.find('person')!;
  const down = (name: string) => Number(og.input.action(w, name)?.down === true);
  const x = down('left') - down('right'), z = down('forward') - down('back');
  const pace = (down('run') ? 3.6 : 1.4) / (Math.hypot(x, z) || 1);
  const { heading, velocity: move } = must(og.anim.travel(w, actor, {
    heading: og.transform.heading(must(w.get(motor, og.Transform)).quaternion), velocity: { x: x * pace, y: 0, z: z * pace }, dt: time.scaledDt,
  }));
  must(w.set(motor, og.Transform, { quaternion: og.transform.fromHeading(heading) }));
  must(w.set(motor, og.CharacterController, { move }));
  // Held, Space takes what is ahead. On a ladder W and S go up and down; S and Space at its top climb down.
  must(w.set(motor, og.Climber, { climb: down('climb') > 0, along: z }));
});

const follow = defineSystem('Follow', { phase: 'late', reads: [og.Transform], writes: [og.Camera] }, (_, _time, w) => {
  const { x, y, z } = must(w.get(w.find('motor')!, og.Transform)).position, camera = must(w.resource(og.Camera));
  camera.position = { x: x - 4, y: y + 2.2, z: z - 4 };
  camera.quaternion = og.transform.lookAt(camera.position, { x, y: y + 1, z });
});

export default og.game({ tick: 60, seed: 1, systems: [drive, ...og.systems.climb, follow], start(w) {
  for (const [name, control] of Object.entries({
    forward: 'KeyW', back: 'KeyS', left: 'KeyA', right: 'KeyD', run: 'ShiftLeft', climb: 'Space',
  })) must(og.input.defineAction(w, { name, bindings: [{ control }] }));
  // Any og.Collider is climbed: a wall to vault, a platform to climb and another with a ladder.
  const material = must(og.render.standardMaterial(w, { color: { r: 0.5, g: 0.48, b: 0.45 } }));
  const box = (x: number, y: number, z: number, width: number, height: number, depth: number) => {
    const e = must(w.spawn({ position: { x, y: y + height / 2, z } }));
    must(w.insert(e, og.Collider, { shape: 'box', size: { x: width, y: height, z: depth } }));
    must(w.insert(e, og.Mesh, { geometry: must(og.render.boxGeometry(w, { width, height, depth })), material }));
  };
  box(0, -0.5, 0, 100, 0.5, 100);
  box(0, 0, 4, 3, 1, 0.4);
  box(0, 0, 10, 3, 1.8, 4);
  box(4, 0, 10, 3, 2.9, 3.88);
  const ladder = must(w.spawn({ position: { x: 4, y: 0, z: 8 }, quaternion: og.transform.fromHeading(Math.PI) }));
  must(w.insert(ladder, og.Ladder, { height: 2.9 }));
  for (let i = 0; i < 10; i++) {
    const rung = must(w.spawn({ parent: ladder, position: { x: 0, y: 0.29 * (i + 0.6), z: 0 } }));
    must(w.insert(rung, og.Mesh, { geometry: must(og.render.boxGeometry(w, { width: 0.5, height: 0.03, depth: 0.03 })), material }));
  }
  const sun = must(w.spawn({ quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.5, y: -0.85, z: 0.6 }) }));
  must(w.insert(sun, og.DirectionalLight, { intensity: 2, castShadow: true }));
  const motor = must(w.spawn({ name: 'motor' }));
  const actor = must(w.instantiate(must(og.load.gltf(w, 'base/person')), { name: 'person', parent: motor }));
  const { skeleton } = must(og.load.animation(w, 'base/person'));
  must(w.insert(motor, og.Collider, { shape: 'capsule', radius: 0.3, height: 1.15, offset: { x: 0, y: 0.88, z: 0 } }));
  must(w.insert(motor, og.CharacterController, { stepHeight: 0.25, snapDistance: 0.3 }));
  must(w.insert(motor, og.Climber, { body: actor }));
  must(w.insert(actor, og.Skeleton, { asset: skeleton }));
  const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: skeleton }));
  must(w.insert(actor, og.AnimationGraph, { asset: must(og.anim.graph(w, og.anim.stride({
    still: clip('walk#still'), start: clip('walk#start'), walk: clip('walk#walk'), run: clip('run#run'),
    stop: clip('walk#stop'), turnLeft: clip('walk#turnLeft'), turnRight: clip('walk#turnRight'),
  }))) }));
} });
```"#]
/// An enemy takes the same component. Join the ground before a wall, a ledge or a ladder with its far side by an og.nav link of kind `jump` or `ladder` with `game: true`: as its og.NavAgent comes to the link it climbs by itself, and the system ends the crossing (og.nav.finishLink). With an og.CharacterController give the agent `drive: false` and walk towards its `waypoint` while its status is NAV_MOVING, or both move it. Only a ladder is climbed down; make the link up a ledge one-way.
/// The same ticks give the same moves: everything it knows is in its fields.
#[og::aliases(
    "parkour, mantle, mantling, ledge grab, ledge climb, climb up, climb wall, vault over, vaulting, hurdle, obstacle, hop fence, ladder climbing, climb ladder, traversal, freerunning, Unreal motion warping traversal, Assassin's Creed climbing"
)]
#[og::component]
pub struct Climber {
    /// Look for something to climb and take it. Hold it while running up: the move starts once near enough.
    pub climb: bool,
    /// Up (1) or down (-1) the ladder it is on, at `ladderSpeed`; 0 rests on the nearest rungs. Off at either end.
    #[og::min(-1)]
    #[og::max(1)]
    pub along: f32,
    /// Let go of what it is on: it falls. A blow that staggers it (og.Hurt.staggeredUntil) and its death (og.Health.dead) make it let go too, and it takes nothing until the stagger ends.
    pub release: bool,
    /// The entity with the og.Skeleton, a child of this one; 0 is this one.
    pub body: Entity,
    /// How far ahead a wall may be for a move to start.
    #[og::default(1.6)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(m)]
    #[og::tunable]
    pub reach: f32,
    /// A lower wall is left alone: the controller steps or jumps.
    #[og::default(0.5)]
    #[og::min(0.3)]
    #[og::unit(m)]
    #[og::tunable]
    pub minHeight: f32,
    /// The highest ledge it climbs. Above 2.5 m it leaps farther than people do.
    #[og::default(2.4)]
    #[og::min(0)]
    #[og::max(3)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxHeight: f32,
    /// The highest wall it vaults; 0 vaults none and climbs instead.
    #[og::default(1.25)]
    #[og::min(0)]
    #[og::max(1.6)]
    #[og::unit(m)]
    #[og::tunable]
    pub vaultHeight: f32,
    /// The thickest wall it vaults; a thicker one is climbed.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1.5)]
    #[og::unit(m)]
    #[og::tunable]
    pub vaultDepth: f32,
    /// How fast vaults and climbs play. A vault goes up to half as fast again at a run.
    #[og::default(1.15)]
    #[og::min(0.25)]
    #[og::max(3)]
    #[og::tunable]
    pub speed: f32,
    /// How fast it goes up and down a ladder.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(3)]
    #[og::unit(mps)]
    #[og::tunable]
    pub ladderSpeed: f32,
    /// The collider layers it climbs; 0 is every layer.
    pub mask: u32,
    /// Written: what it is doing.
    #[og::readonly]
    pub r#move: ClimbMove,
    /// Written: the og.Ladder it is on.
    #[og::weak]
    #[og::readonly]
    pub ladder: Entity,
    /// Written: where the face it climbs meets its ground, before it.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub foot: Vector3,
    /// Written: the way it climbs, about +Y.
    #[og::unit(rad)]
    #[og::readonly]
    pub heading: f32,
    /// Written: the top's height over `foot`.
    #[og::unit(m)]
    #[og::readonly]
    pub height: f32,
    /// Written: how thick the vaulted wall is.
    #[og::unit(m)]
    #[og::readonly]
    pub depth: f32,
    /// Written: how far the ground beyond a vaulted wall is over `foot`.
    #[og::unit(m)]
    #[og::readonly]
    pub drop: f32,
    /// Written: how far past the face it comes to stand.
    #[og::unit(m)]
    #[og::readonly]
    pub landing: f32,
    /// Written: the clip it plays: 0 vault, 1 climb, 2 climbHigh, 3 ladder.
    #[og::readonly]
    pub clip: u32,
    /// Written: seconds into the clip.
    #[og::unit(s)]
    #[og::readonly]
    pub time: f32,
    /// Written: how fast the clip plays; below 0 it climbs down from a ladder's top.
    #[og::readonly]
    pub rate: f32,
    /// Written: turns of hands and feet up the ladder, two rungs each.
    #[og::readonly]
    pub rungs: f32,
    /// Written: seconds since the move began.
    #[og::unit(s)]
    #[og::readonly]
    pub since: f32,
    /// Written: how far it still is off the clip's way, which it eases onto.
    #[og::unit(m)]
    #[og::readonly]
    pub off: Vector3,
    /// Written: how far it is still turned from `heading`.
    #[og::unit(rad)]
    #[og::readonly]
    pub turned: f32,
}

/// Written by og.systems.climb beside an og.Climber: the limbs it reaches with, and what a move has taken from the body until it is over. Whatever ends a move gives it back, and so does removing the og.Climber half way.
#[og::component]
pub struct Climbing {
    /// The entity whose og.Skeleton it moves.
    #[og::weak]
    #[og::readonly]
    pub body: Entity,
    /// The og.IkChain entity of its right hand.
    #[og::weak]
    #[og::readonly]
    pub rightHand: Entity,
    /// See rightHand.
    #[og::weak]
    #[og::readonly]
    pub leftHand: Entity,
    /// See rightHand.
    #[og::weak]
    #[og::readonly]
    pub rightFoot: Entity,
    /// See rightHand.
    #[og::weak]
    #[og::readonly]
    pub leftFoot: Entity,
    /// A move has the body: what follows is what it was before.
    #[og::readonly]
    pub taken: bool,
    /// Its og.Collider.mask: on the way it passes through what it climbs, and is still hit.
    #[og::readonly]
    pub collides: u32,
    /// Its og.CharacterController.gravityScale.
    #[og::readonly]
    pub gravity: f32,
    /// Its og.CharacterController.footLock.
    #[og::readonly]
    pub footLock: bool,
    /// It holds an og.NavAgent with `drive` false on its link: `drive` is true until the move is over.
    #[og::readonly]
    pub held: bool,
}

/// A ladder for an og.Climber, upright: the entity stands at its foot with its +Z towards who climbs it. `height` is where one steps off at the top, level with the floor there. og.procgen.prop's `ladder` has its rungs where the defaults put them; for another give `rungs` and `first`.
#[og::aliases("ladder, rungs, climbable ladder, ladder volume")]
#[og::component]
pub struct Ladder {
    /// From its foot to the floor it leads to.
    #[og::default(2.6)]
    #[og::min(1)]
    #[og::unit(m)]
    pub height: f32,
    /// How many rungs, evenly apart over `height`; 0 is one every 29 cm.
    #[og::min(0)]
    pub rungs: u32,
    /// The lowest rung's height; 0 is six tenths of the way from one to the next.
    #[og::min(0)]
    #[og::unit(m)]
    pub first: f32,
}
