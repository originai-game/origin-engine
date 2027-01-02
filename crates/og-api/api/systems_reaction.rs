//! The records og.systems.reaction carries out: an og.Reaction answers each og.Damaged of its entity with its body. A blow moves the trunk, head and arms from where and which way it struck; a hard one knocks the person down as an og.Ragdoll; who lives gets up again by a recorded clip, from the back or the front as it lies.
#![og::module(reaction, core(Reaction))]

/// What an og.Reaction is doing.
pub enum ReactionState {
    /// Nothing: the game moves it.
    none,
    /// Trunk, head and arms give way to a blow. The game still moves it.
    flinch,
    /// It falls or lies, limp.
    down,
    /// It gets up.
    rise,
}

/// A ReactionState field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ReactionState)]
pub struct ReactionState;

/// A person, player or enemy, whose body takes blows. Put it beside the og.Health and the og.CharacterController, and list og.systems.reaction last: `systems: [...og.systems.combat, ...yours, ...og.systems.climb, ...og.systems.reaction]`. Every og.Damaged that is not over time moves it, by where and which way it struck: lightly, from `heavy` hard, and from `fall` it is knocked down. Death knocks it down for good. While it is down or gets up the system has the body: the game's `move` does nothing, and an og.NavAgent is held. Read `state` to leave input and attacks out. og.Hurt.knockback carries on beside it, and a climb lets go.
/// The system gives the body an og.Ragdoll at a blow and takes it away again. One the game gave it stays, but a blow sets its bones and how they move, and leaves its weight at 0: set what the game needs as it goes limp by itself.
/// The same ticks give the same falls: the body is simulated, and everything else it knows is in its fields.
/// Install the clips with `og apply --ops '[{"op":"installPack","kind":"anim","pack":"everyday"}]'`. A whole game: WASD walks, and J, K and L strike the other person lightly, hard and to the ground.
#[doc = r#"```ts
// content/person.ts
import { file } from '@origingame/engine/author';
export default file.model({ kind: 'geometry', desc: { items: [
  { name: 'cloth', input: { kind: 'material', desc: { color: [0.2, 0.3, 0.45], roughness: 0.8 } } },
  { name: 'person', input: { kind: 'human', desc: { height: 1.75, suit: {}, materials: { suit: 'cloth' } } } },
] } });

// src/main.ts
import { defineSystem, og, vec3, type Entity, type Result, type World } from '@origingame/engine';

const must = <T>(r: Result<T>): T => { if (!r.ok) throw Error(r.reason); return r.value; };

const play = defineSystem('Play', {
  reads: [og.Input, og.Reaction], writes: [og.Transform, og.AnimationGraph, og.Skeleton, og.CharacterController, og.Health, og.Hurt, og.Guard, og.Damaged, og.Parried, og.PoiseBroken, og.Died],
}, (_, time, w) => {
  const down = (name: string) => Number(og.input.action(w, name)?.down === true);
  for (const motor of must(og.play.entitiesWith(w, 'og.Reaction'))) {
    const { body, state } = must(w.get(motor, og.Reaction)), at = must(w.get(motor, og.Transform));
    // While it lies or gets up the system has it.
    if (state === 'down' || state === 'rise') continue;
    const mine = motor === w.find('hero');
    const x = mine ? down('left') - down('right') : 0, z = mine ? down('forward') - down('back') : 0, pace = 1.4 / (Math.hypot(x, z) || 1);
    const { heading, velocity: move } = must(og.anim.travel(w, body, { heading: og.transform.heading(at.quaternion), velocity: { x: x * pace, y: 0, z: z * pace }, dt: time.scaledDt }));
    must(w.set(motor, og.Transform, { quaternion: og.transform.fromHeading(heading) }));
    must(w.set(motor, og.CharacterController, { move }));
    const blow = og.input.consume(w, 'jab') ? 8 : og.input.consume(w, 'punch') ? 20 : og.input.consume(w, 'kick') ? 40 : 0;
    if (!mine || !blow) continue;
    for (const other of must(og.play.entitiesWith(w, 'og.Reaction'))) {
      const d = vec3.sub(must(w.get(other, og.Transform)).position, at.position), far = vec3.length(d);
      if (other === motor || far > 1.6) continue;
      const back = vec3.scale(d, -1 / far);
      // Any damage will do: a sword's og.HitVolume or an og.Projectile reports where it struck by itself.
      must(og.combat.damage(w, { target: other, source: motor, amount: blow, normal: back, point: vec3.add(vec3.add(at.position, d), { x: back.x * 0.15, y: 1.35, z: back.z * 0.15 }) }));
    }
  }
});

const follow = defineSystem('Follow', { phase: 'late', reads: [og.Transform], writes: [og.Camera] }, (_, _time, w) => {
  const { x, z } = must(w.get(w.find('hero')!, og.Transform)).position, camera = must(w.resource(og.Camera));
  camera.position = { x: x - 4, y: 2.2, z: z - 2 };
  camera.quaternion = og.transform.lookAt(camera.position, { x, y: 0.9, z: z + 0.8 });
});

function person(w: World, name: string, z: number, heading: number): Entity {
  const motor = must(w.spawn({ name, position: { x: 0, y: 0, z }, quaternion: og.transform.fromHeading(heading) }));
  const body = must(w.instantiate(must(og.load.gltf(w, 'base/person')), { parent: motor })), { skeleton } = must(og.load.animation(w, 'base/person'));
  must(w.insert(motor, og.Collider, { shape: 'capsule', radius: 0.3, height: 1.15, offset: { x: 0, y: 0.88, z: 0 } }));
  must(w.insert(motor, og.CharacterController, {}));
  must(w.insert(motor, og.Health, { value: 100, max: 100 }));
  must(w.insert(motor, og.Hurt, { staggerTicks: 20 }));
  must(w.insert(motor, og.Reaction, { body }));
  must(w.insert(body, og.Skeleton, { asset: skeleton }));
  const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: skeleton }));
  must(w.insert(body, og.AnimationGraph, { asset: must(og.anim.graph(w, og.anim.stride({
    still: clip('walk#still'), start: clip('walk#start'), walk: clip('walk#walk'), run: clip('run#run'),
    stop: clip('walk#stop'), turnLeft: clip('walk#turnLeft'), turnRight: clip('walk#turnRight'),
  }))) }));
  return motor;
}

export default og.game({ tick: 60, seed: 1, systems: [...og.systems.combat, play, ...og.systems.reaction, follow], start(w) {
  for (const [name, control] of Object.entries({
    forward: 'KeyW', back: 'KeyS', left: 'KeyA', right: 'KeyD', jab: 'KeyJ', punch: 'KeyK', kick: 'KeyL',
  })) must(og.input.defineAction(w, { name, bindings: [{ control }] }));
  const ground = must(w.spawn({ position: { x: 0, y: -0.25, z: 0 } }));
  must(w.insert(ground, og.Collider, { shape: 'box', size: { x: 100, y: 0.5, z: 100 } }));
  must(w.insert(ground, og.Mesh, { geometry: must(og.render.boxGeometry(w, { width: 100, height: 0.5, depth: 100 })), material: must(og.render.standardMaterial(w, { color: { r: 0.5, g: 0.48, b: 0.45 } })) }));
  const sun = must(w.spawn({ quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.5, y: -0.85, z: 0.6 }) }));
  must(w.insert(sun, og.DirectionalLight, { intensity: 2, castShadow: true }));
  person(w, 'hero', 0, 0);
  person(w, 'other', 1.1, Math.PI);
} });
```"#]
#[og::aliases(
    "hit reaction, flinch, hit react, stagger animation, knockdown, knocked down, fall over, get up, getting up, stand up, ragdoll recovery, death ragdoll, active ragdoll, physical hit reaction"
)]
#[og::component]
pub struct Reaction {
    /// The entity with the og.Skeleton, a child of this one; 0 is this one.
    pub body: Entity,
    /// From this share of og.Health.max a blow is a hard one.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::tunable]
    pub heavy: f32,
    /// From this share of og.Health.max a blow knocks it down; 0 never does.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::tunable]
    pub fall: f32,
    /// How hard a light blow pushes the trunk, and a hard one three times as much; 0 does not show blows.
    #[og::default(22)]
    #[og::min(0)]
    #[og::max(200)]
    #[og::tunable]
    pub push: f32,
    /// How fast a blow that knocks it down throws it.
    #[og::default(2.5)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(mps)]
    #[og::tunable]
    pub throwSpeed: f32,
    /// Knock it down now, without a blow: an explosion, a slip, a trap. Read once.
    pub knock: bool,
    /// The way the next fall goes, added to `throwSpeed`'s: for `knock`.
    #[og::unit(mps)]
    pub thrown: Vector3,
    /// Death knocks it down. False leaves the death to the game.
    #[og::default(true)]
    pub dies: bool,
    /// How long it lies still before it gets up.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub lie: f32,
    /// How fast it gets up: 1 is as recorded, some 4 seconds.
    #[og::default(1.8)]
    #[og::min(0.25)]
    #[og::max(4)]
    #[og::tunable]
    pub riseSpeed: f32,
    /// The collider layers a fallen body lies on and strikes; 0 is every layer.
    pub mask: u32,
    /// Written: what it is doing.
    #[og::readonly]
    pub state: ReactionState,
    /// Written: seconds in this state.
    #[og::unit(s)]
    #[og::readonly]
    pub since: f32,
    /// Written: seconds the fallen body has lain still.
    #[og::unit(s)]
    #[og::readonly]
    pub still: f32,
    /// Written: it got up, or gets up, from its front instead of its back.
    #[og::readonly]
    pub front: bool,
    /// Written: seconds into the clip it gets up by.
    #[og::unit(s)]
    #[og::readonly]
    pub time: f32,
    /// Written: where it got up from.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub from: Vector3,
}

/// Written by og.systems.reaction beside an og.Reaction: a blow on its way into the body, and what a fall has taken from the body until it stands again. Removing the og.Reaction half way gives it back.
#[og::component]
pub struct Reacting {
    /// The entity whose og.Skeleton it moves, and which has an og.Ragdoll from a blow until it has passed.
    #[og::weak]
    #[og::readonly]
    pub body: Entity,
    /// Its bones are the system's: from a blow until it has passed.
    #[og::readonly]
    pub limp: bool,
    /// The game gave it its og.Ragdoll, which stays.
    #[og::readonly]
    pub own: bool,
    /// What the next tick pushes `bone` with: a bone takes a push once it is simulated.
    #[og::readonly]
    pub blow: Vector3,
    /// Where the blow struck; zero once it is dealt with.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub point: Vector3,
    /// The ragdoll bone it pushes; -1 is the one nearest to `point`.
    #[og::readonly]
    pub bone: i32,
    /// Where the fallen hips were a tick ago.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub hips: Vector3,
    /// It climbed a tick ago: who lets go is put clear of the wall first, and falls a tick later.
    #[og::readonly]
    pub climbs: bool,
    /// A fall has the body: what follows is what it was before.
    #[og::readonly]
    pub taken: bool,
    /// Its og.Collider.mask: nothing bumps into where it stood.
    #[og::readonly]
    pub collides: u32,
    /// Its og.CharacterController.gravityScale.
    #[og::readonly]
    pub gravity: f32,
    /// Its og.CharacterController.footLock.
    #[og::readonly]
    pub footLock: bool,
}
