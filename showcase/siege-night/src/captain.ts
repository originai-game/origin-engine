// The gate captain. He carries no sword: a pavise on his arm, a torch in his
// hand and the city's banner at his back. A press of the shield shoves whoever
// is before him into those behind; held, it stands, and all who lean on it are
// weight he gives back when he lets go. He runs behind it through a crowd,
// and throws pitch where a fire is wanted. The rest is the city's to do
// (garrison.ts, engines.ts, tolls.ts), at his word.
import { bool, defineComponent, defineSystem, f32, math, og, quat, u32, vec3, type Ability, type World } from "@origingame/engine";
import { DASH, HEAVE, SHIELD, SHOVE, SIGNAL_TICKS, THROW, WEIGHT } from "../lib/moves.ts";
import { TOLLS } from "../lib/tolls.ts";
import { Timber } from "../lib/timber.ts";
import { Blow, Stand, strike } from "./blows.ts";
import { solid } from "./field.ts";
import { wood } from "./fortress.ts";
import { LAYER_BODIES, LAYER_RUBBLE, LAYER_WALL, LAYER_WORLD } from "./layers.ts";
import { must } from "./must.ts";
import { Pitch, Pot, hurl } from "./pitch.ts";

export const VIEW = "third-person-3d";
export const CAPTAIN = { health: 340, speed: 5.4, setSpeed: 1.5, breath: 8, breathAfter: 100 } as const;
/** He takes his stand east of the gate and looks along the wall at what comes down the pass. */
const START = -1.93;
/** The tag on him while something holds him: it blocks his abilities. */
const BUSY = "State.Busy";
const TORCHLIGHT = 5;

/** What he is doing; the graph's `action` (content/anim/captain.ts). */
export const enum Act { Move, Set, Shove, Heave, Dash, Throw, Signal, Flinch, Broken, Call, Fall }

export const Captain_ = defineComponent("Captain", {
  act: u32(Act.Move), since: u32(0), facing: f32(START), busy: bool(false),
  /** What the shield can still take, and the weight that leans on it, in bodies. */
  shield: f32(SHIELD.full), weight: f32(0),
  /** The share of WEIGHT.full the last heave gave back, and the tick the last push landed. */
  heaved: f32(0), pushed: u32(0),
  /** A press of the shield not yet answered. */
  asked: bool(false),
  /** Where the pot is to go, and the ticks he was last hurt and last staggered. */
  aimX: f32(0), aimZ: f32(0), hurtAt: u32(0), reeled: u32(0),
});

function jointIndex(world: World, name: string): number {
  const anim = must(og.load.animation(world, "base/models/captain"));
  const at = anim.skinJoints[0]?.findIndex((n) => anim.nodes[n] === name) ?? -1;
  if (at < 0) throw new Error(`base/models/captain has no joint ${name}`);
  return at;
}

/** A pavise about its middle, its face to +Z: planks bowed a little, a rib down them, the painted front, an iron rim. */
function startPavise(world: World): void {
  const W = 0.43, H = 0.66, bow = 0.09, n = 6;
  const at = (i: number) => { const x = -W + (2 * W * i) / n; return [x, bow * (1 - (x / W) ** 2)] as const; };
  const positions: number[] = [], normals: number[] = [], uvs: number[] = [], indices: number[] = [];
  for (let i = 0; i <= n; i++) for (const y of [-H, H]) { const [x, z] = at(i); positions.push(x, y, z + 0.018); normals.push((2 * bow * x) / W ** 2, 0, 1); uvs.push(i / n, y < 0 ? 1 : 0); }
  for (let i = 0; i < n; i++) indices.push(2 * i, 2 * i + 2, 2 * i + 3, 2 * i, 2 * i + 3, 2 * i + 1);
  const body = new Timber();
  for (let i = 0; i < n; i++) { const [x, z] = at(i), [X, Z] = at(i + 1); body.face([X, -H, Z - 0.02], [x, -H, z - 0.02], [x, H, z - 0.02], [X, H, Z - 0.02]).limb([x, H, z], [X, H, Z], 0.026, 0.026, 5).limb([x, -H, z], [X, -H, Z], 0.026, 0.026, 5); }
  for (const s of [-1, 1]) body.limb([s * W, -H, 0], [s * W, H, 0], 0.026, 0.026, 5);
  body.limb([0, -H - 0.09, bow + 0.01], [0, H, bow + 0.01], 0.022, 0.022, 5).limb([-0.2, 0.1, -0.03], [0.2, 0.1, -0.03], 0.017, 0.017, 6).limb([-0.18, 0.1, -0.03], [-0.18, 0.1, 0.06], 0.017, 0.017, 5).limb([0.18, 0.1, -0.03], [0.18, 0.1, 0.06], 0.017, 0.017, 5);
  const e = must(world.spawn({ name: "pavise-pattern", position: { x: 0, y: -50, z: 0 } }));
  must(world.insert(e, og.Mesh, { geometry: solid(world, body), material: must(og.render.standardMaterial(world, { color: { r: 0.075, g: 0.065, b: 0.06 }, metalness: 0.6, roughness: 0.6 })), castShadow: true }));
  const face = must(world.spawn({ name: "pavise-pattern/face", position: { x: 0, y: -50, z: 0 } }));
  must(world.insert(face, og.Mesh, { geometry: must(og.render.bufferGeometry(world, { positions: new Float32Array(positions), normals: new Float32Array(normals), uvs: new Float32Array(uvs), indices: new Uint32Array(indices) })), material: must(og.render.standardMaterial(world, { map: must(og.load.texture(world, "base/textures/pavise-diff")), roughness: 0.75, side: "double" })), castShadow: true }));
}

export function startCaptain(world: World): void {
  must(og.rig.defineInput(world, VIEW));
  const action = (name: string, label: string, bufferTicks: number, controls: string[]) =>
    must(og.input.defineAction(world, { name, label, actionMap: "gameplay", bufferTicks, bindings: controls.map((control) => ({ control })) }));
  action("shield", "Shield", 8, ["mouse.left", "KeyJ", "pad.x"]);
  action("pitch", "Pitch", 8, ["mouse.right", "KeyK", "pad.y"]);
  action("dash", "Charge", 8, ["Space", "KeyL", "pad.a"]);

  const anim = must(og.load.animation(world, "base/models/captain"));
  const k = must(world.instantiate(must(og.load.gltf(world, "base/models/captain")), { name: "captain", position: { x: 11, y: 0, z: -9.5 }, quaternion: og.transform.fromHeading(START) }));
  must(world.insert(k, og.Skeleton, { asset: anim.skeleton, rootMotion: "off" }));
  must(world.insert(k, og.AnimationGraph, { asset: must(og.load.animgraph(world, "base/anim/captain")) }));
  for (const foot of ["leftFoot", "rightFoot"]) {
    const f = must(world.spawn({ name: `captain/${foot}`, parent: k }));
    must(world.insert(f, og.FootLock, { skeleton: k, foot: jointIndex(world, foot), groundReach: 0.35, pelvisDrop: 0.12, release: 0.12, maxDistance: 0.45 }));
  }
  must(world.insert(k, Captain_, {}));
  must(world.insert(k, og.Collider, { shape: "capsule", radius: 0.36, height: 1.1, offset: { x: 0, y: 0.91, z: 0 }, layers: LAYER_BODIES, mask: ~LAYER_RUBBLE >>> 0 }));
  must(world.insert(k, og.CharacterController, { mass: 95, pushStrength: 900, stepHeight: 0.45, snapDistance: 0.35 }));
  must(world.insert(k, og.Health, { value: CAPTAIN.health, max: CAPTAIN.health }));
  must(world.insert(k, og.Hurt, { invulnerableTicks: 34, staggerTicks: 14, knockback: 2 }));

  startPavise(world);
  const shield = must(world.spawn({ name: "captain/pavise", parent: k }));
  for (const part of ["", "/face"]) {
    const { geometry, material } = must(world.get(world.find(`pavise-pattern${part}`)!, og.Mesh));
    const on = part === "" ? shield : must(world.spawn({ name: "captain/pavise/face", parent: shield }));
    must(world.insert(on, og.Mesh, { geometry, material, castShadow: true, receiveShadow: true }));
  }

  const torch = must(world.instantiate(must(og.load.gltf(world, "base/models/torch")), { name: "captain/torch", parent: k }));
  const fire = must(world.spawn({ name: "captain/torch/fire", parent: torch, position: { x: 0, y: 0.42, z: 0 } }));
  must(world.insert(fire, og.Vfx, { asset: must(og.load.vfx(world, "base/fx/brand")), scale: 0.3, seed: 5, priority: 4, startTick: world.tick }));
  must(world.insert(fire, og.PointLight, { color: { r: 1, g: 0.5, b: 0.18 }, intensity: TORCHLIGHT, distance: 10, radius: 0.15, mobility: "movable" }));

  const held = must(world.get(world.find("pot-pattern")!, og.Mesh));
  const pot = must(world.spawn({ name: "captain/pot", parent: k, position: { x: 0.0068, y: -0.0919, z: 0.1457 }, quaternion: { x: 0.8791, y: -0.1944, z: 0.3323, w: 0.2811 }, scale: { x: 0.001, y: 0.001, z: 0.001 } }));
  must(world.insert(pot, og.Mesh, { geometry: held.geometry, material: held.material, castShadow: true }));
  must(world.insert(pot, og.BoneAttachment, { bone: GRIPS.torch.hand }));

  // His hands go where the move wants what they hold (HOLDS).
  for (const [e, { hand, turn, wrist }] of [[shield, GRIPS.pavise], [torch, GRIPS.torch]] as const) {
    must(world.set(e, og.Transform, { position: vec3.applyQuaternion(vec3.scale(wrist, -1), turn), quaternion: turn }));
    must(world.insert(e, og.BoneAttachment, { bone: hand }));
  }
  for (const [hand, side] of [["leftHand", 1], ["rightHand", -1]] as const) {
    const e = must(world.spawn({ name: `captain/${hand}`, parent: k, bare: true }));
    must(world.insert(e, og.IkChain, { skeleton: k, bone: hand, space: "model", target: { x: 0.35 * side, y: 1.1, z: 0.35 }, pole: { x: 0.75 * side, y: 0.7, z: -0.35 } }));
  }

  // The banner stands over any crowd, so he is found in one.
  const back = must(world.spawn({ name: "captain/banner", parent: k, position: { x: 0, y: 1.32, z: -0.24 }, quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -0.1) }));
  must(world.insert(back, og.Mesh, { geometry: solid(world, new Timber().limb([0, -0.55, 0], [0, 1.95, -0.12], 0.02, 0.016, 6).limb([-0.36, 1.8, -0.11], [0.36, 1.8, -0.11], 0.014, 0.014, 5)), material: wood(world, { r: 0.1, g: 0.065, b: 0.04 }), castShadow: true }));
  const cloth = must(world.spawn({ name: "captain/banner/cloth", parent: back, position: { x: 0, y: 1.78, z: -0.11 }, quaternion: og.transform.fromHeading(Math.PI) }));
  must(world.insert(cloth, og.Cloth, { columns: 7, rows: 13, spacing: 0.1, density: 0.7, drag: 0.4, lift: 0.12, bending: 0.03, radius: 0, material: must(og.render.standardMaterial(world, { map: must(og.load.texture(world, "base/textures/banner-diff")), roughness: 0.9, side: "double" })), simulation: "visual" }));

  const ability = (name: string, act: string, desc: Partial<Ability>) =>
    must(world.insert(must(world.spawn({ name, parent: k, bare: true })), og.Ability, { owner: k, action: act, maxCharges: 1, charges: 1, blockTag: "State", ...desc }));
  ability("captain/pitch", "pitch", { maxCharges: 3, charges: 3, rechargeTicks: 420, lockTicks: THROW.end });
  ability("captain/dash", "dash", { maxCharges: 2, charges: 2, rechargeTicks: 150, lockTicks: DASH.ticks });

  must(og.rig.attach(world, k, { view: VIEW, fov: 56, distance: 5.6, polar: 1.13, azimuth: START + Math.PI, shoulder: { x: 0.75, y: 0.3 }, eyeHeight: 1.6 }));
  must(world.set(k, og.OrbitCamera, { minDistance: 2.6, maxDistance: 9, minPolarAngle: 0.6, maxPolarAngle: 1.75, smoothTime: 0.08, collide: true, radius: 0.25, recoverTime: 0.25, collisionMask: LAYER_WORLD | LAYER_WALL }));
  must(world.resource(og.Camera)).near = 0.05;
}
type Hold = readonly [x: number, y: number, z: number, yaw: number, pitch: number];
/** Where the middle of the pavise and the grip of the torch are in each act, about his feet, +Z ahead and +X at his left. */
const HOLDS: Record<Act, { pavise: Hold; torch: Hold; quick: number }> = {
  [Act.Move]: { pavise: [0.4, 0.98, 0.2, 0.85, 0], torch: [-0.4, 1.2, 0.36, 0, 0.2], quick: 11 },
  [Act.Set]: { pavise: [0.04, 0.8, 0.56, 0, 0.1], torch: [-0.46, 1.28, 0.2, 0, 0.1], quick: 20 },
  [Act.Shove]: { pavise: [0, 1.06, 0.86, 0, -0.12], torch: [-0.44, 1.2, 0.26, 0, 0.3], quick: 30 },
  [Act.Heave]: { pavise: [0, 1.18, 0.95, 0, -0.42], torch: [-0.5, 1.3, 0.05, 0, -0.3], quick: 34 },
  [Act.Dash]: { pavise: [0.04, 0.94, 0.72, 0, 0.16], torch: [-0.5, 1.12, 0, 0, -0.5], quick: 24 },
  [Act.Throw]: { pavise: [0.5, 0.92, 0.16, 1.1, 0], torch: [-0.35, 0.9, -0.2, 0, 0], quick: 16 },
  [Act.Signal]: { pavise: [0.36, 0.96, 0.28, 0.6, 0], torch: [-0.3, 1.9, 0.2, 0, 0.15], quick: 18 },
  [Act.Flinch]: { pavise: [0.3, 1.02, 0.34, 0.5, 0], torch: [-0.5, 1, 0.1, 0, 0.3], quick: 18 },
  [Act.Broken]: { pavise: [0.62, 0.72, 0.1, 1.2, 0.35], torch: [-0.55, 0.95, 0.05, 0, 0.5], quick: 16 },
  [Act.Call]: { pavise: [0.4, 0.98, 0.2, 0.85, 0], torch: [-0.26, 1.94, 0.14, 0, 0], quick: 8 },
  [Act.Fall]: { pavise: [0.75, 0.12, 0.35, 0.4, -1.5], torch: [-0.8, 0.08, 0.3, 0.6, 1.5], quick: 7 },
};
/** How a closed fist holds each: the thing's turn in the hand's bone, and the wrist's place about the thing, the fingers' reach behind its grip. */
const GRIPS = {
  pavise: { hand: "leftHand", turn: { x: -0.09713, y: 0.57768, z: -0.70058, w: 0.40747 }, wrist: { x: -0.004, y: 0.148, z: -0.16 } },
  torch: { hand: "rightHand", turn: { x: 0.37443, y: -0.42108, z: 0.19661, w: 0.80239 }, wrist: { x: -0.048, y: 0.005, z: -0.129 } },
} as const;
/** His hands move what is in them to where `act` has it. */
function hold(world: World, act: Act, age: number, dt: number): void {
  const h = HOLDS[act], u = 1 - math.exp(-h.quick * dt);
  for (const what of ["pavise", "torch"] as const) {
    const [x, y, z, yaw, pitch] = h[what], { hand, turn, wrist } = GRIPS[what];
    const to = quat.multiply(og.transform.fromHeading(yaw), og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, pitch));
    const chain = world.find(`captain/${hand}`)!, from = must(world.get(chain, og.IkChain));
    // A pot is thrown with the hand the torch was in.
    const weight = from.weight + ((act === Act.Throw && what === "torch" ? 0 : 1) - from.weight) * u;
    must(world.set(chain, og.IkChain, {
      target: vec3.lerp(from.target, vec3.add({ x, y, z }, vec3.applyQuaternion(wrist, to)), u),
      targetQuaternion: quat.slerp(from.targetQuaternion, quat.multiply(to, quat.invert(turn)), u), weight, rotationWeight: weight,
    }));
  }
  const shown = (name: string, on: boolean) => {
    const e = world.find(name)!, size = on ? 1 : 0.001;
    if (must(world.get(e, og.Transform)).scale.x === size) return false;
    must(world.set(e, og.Transform, { scale: { x: size, y: size, z: size } }));
    return true;
  };
  shown("captain/pot", act === Act.Throw && age < THROW.release);
  const lit = act !== Act.Throw;
  if (shown("captain/torch", lit)) {
    must(world.set(world.find("captain/torch/fire")!, og.Vfx, { amount: lit ? 1 : 0 }));
    must(world.set(world.find("captain/torch/fire")!, og.PointLight, { intensity: lit ? TORCHLIGHT : TORCHLIGHT * 0.4 }));
  }
}

/** Who a shove turns to: the nearest of the horde on his feet ahead of him. */
function nearest(world: World, x: number, z: number, heading: number): number | null {
  const ahead = must(og.play.candidates(world, { from: { x, y: 0, z }, forward: { x: math.sin(heading), y: 0, z: math.cos(heading) }, range: 3.6, with: "og.NavAgent", limit: 1 }));
  const foe = ahead[0];
  if (!foe) return null;
  const p = must(world.get(foe.entity, og.Transform)).position;
  return math.atan2(p.x - x, p.z - z);
}

const lerp = ([a, b]: readonly [number, number], u: number) => a + (b - a) * u;

export const Captain = defineSystem(
  "Captain",
  {
    reads: [og.Damaged, og.AbilityUsed, og.Input, og.OrbitCamera, og.Camera, og.Ability, og.Hurt, og.Time],
    writes: [Captain_, Blow, Stand, Pitch, og.Transform, og.CharacterController, og.Health, og.AnimationGraph, og.PointerLock],
    access: { read: [og.NavAgent], write: [Pot, og.IkChain, og.Vfx, og.Mesh, og.Parent, og.FootLock, og.Cloth, og.PointLight] },
    after: ["og.combat"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    const k = world.find("captain");
    if (k === null) return;
    og.rig.pointerLock(world, VIEW, false);
    const dt = time.scaledDt, moving = dt > 0, tick = time.tick;
    const stand = must(world.resource(Stand));
    const c = { ...must(world.get(k, Captain_)) };
    const health = must(world.get(k, og.Health));
    if (health.dead) {
      stand.set = false;
      must(world.set(k, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
      must(og.anim.setParams(world, k, { speed: 0, action: Act.Fall, carry: 0, set: 0 }));
      hold(world, Act.Fall, 0, dt);
      return;
    }
    const t = must(world.get(k, og.Transform));
    const dir = og.rig.move(world, k, VIEW);
    const steering = dir.x * dir.x + dir.z * dir.z > 0.0225;
    const view = must(world.get(k, og.OrbitCamera)).azimuth + Math.PI;
    const down = og.input.isActionDown(world, "shield");
    if (og.input.isActionJustPressed(world, "shield")) c.asked = true;
    const enter = (act: Act) => Object.assign(c, { act, since: tick });
    const age = () => tick - c.since;

    for (const d of world.events(og.Damaged)) if (d.target === k) {
      // One blow in a while staggers him; the rest he stands.
      const staggers = tick - c.reeled > 150;
      c.hurtAt = tick;
      if (staggers && c.act !== Act.Dash && c.act !== Act.Heave && c.act !== Act.Call && c.act !== Act.Broken) { c.reeled = tick; enter(Act.Flinch); }
    }
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability === world.find("captain/dash")) {
        c.facing = steering ? math.atan2(dir.x, dir.z) : view;
        enter(Act.Dash);
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/plough")), parent: k, seed: tick, priority: 3 }));
      } else if (used.ability === world.find("captain/pitch")) {
        // Where he looks, no farther than he can throw.
        const camera = must(world.resource(og.Camera));
        const f = vec3.applyQuaternion({ x: 0, y: 0, z: -1 }, camera.quaternion), flat = math.sqrt(f.x * f.x + f.z * f.z) || 1;
        const reach = f.y < -0.02 ? ((camera.position.y - t.position.y) / -f.y) * flat : 1e3;
        const x = camera.position.x + (f.x / flat) * reach - t.position.x, z = camera.position.z + (f.z / flat) * reach - t.position.z;
        const d = math.sqrt(x * x + z * z) || 1, far = Math.max(4, Math.min(THROW.range, d));
        Object.assign(c, { aimX: t.position.x + (x / d) * far, aimZ: t.position.z + (z / d) * far, facing: math.atan2(x, z) });
        enter(Act.Throw);
      } else if (used.ability === world.find("captain/tolls")) { c.facing = 0; enter(Act.Call); }
      else if (used.ability !== world.find("captain/standard") && (c.act === Act.Move || c.act === Act.Set)) { c.facing = view; enter(Act.Signal); }
    }

    // The shield: down it stands and gathers weight, let go it gives it back.
    const free = c.act === Act.Move || c.act === Act.Set;
    if (free && down && c.shield > 0) { if (c.act !== Act.Set) { enter(Act.Set); c.weight = 0; } }
    else if (c.act === Act.Set || (free && c.asked)) {
      const heavy = c.act === Act.Set && c.weight >= WEIGHT.least;
      if (c.act === Act.Move && steering) c.facing = math.atan2(dir.x, dir.z);
      if (!heavy) c.facing = nearest(world, t.position.x, t.position.z, c.facing) ?? c.facing;
      c.heaved = heavy ? Math.min(1, c.weight / WEIGHT.full) : 0;
      enter(heavy ? Act.Heave : Act.Shove);
      c.asked = false;
    }
    if (c.act === Act.Set) c.asked = false;

    let vx = 0, vz = 0;
    const fx = math.sin(c.facing), fz = math.cos(c.facing);
    const ahead = { x: fx, z: fz };
    switch (c.act as Act) {
      case Act.Move:
        vx = dir.x * CAPTAIN.speed; vz = dir.z * CAPTAIN.speed;
        if (steering) c.facing = math.atan2(dir.x, dir.z);
        break;
      case Act.Set: {
        c.facing = view;
        // He gives ground to what leans on him.
        const lean = 0.05 * stand.press;
        vx = dir.x * CAPTAIN.setSpeed - fx * lean; vz = dir.z * CAPTAIN.setSpeed - fz * lean;
        if (moving) {
          c.weight = stand.press > 0 ? Math.min(WEIGHT.full, c.weight + stand.press * 1.15 * dt) : Math.max(0, c.weight - WEIGHT.slack * dt);
          c.shield = Math.max(0, c.shield - stand.press * SHIELD.press * dt);
        }
        if (c.shield === 0) { enter(Act.Broken); c.weight = 0; og.assert.reachable("the shield is beaten down"); }
        break;
      }
      case Act.Shove: {
        if (age() > 2 && age() < SHOVE.land + 5) { vx = fx * 3.4; vz = fz * 3.4; }
        if (moving && age() === SHOVE.land) {
          strike(world, t.position, { radius: SHOVE.reach, cone: SHOVE.cone, damage: SHOVE.damage, push: SHOVE.push, lift: SHOVE.lift, crush: SHOVE.crush, dir: ahead });
          must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/shove")), position: t.position, quaternion: og.transform.fromHeading(c.facing), seed: tick, priority: 3, params: [0] }));
          c.pushed = tick;
        }
        if (age() >= SHOVE.end || (age() > SHOVE.land + 9 && c.asked)) enter(Act.Move);
        break;
      }
      case Act.Heave: {
        if (age() < HEAVE.land + 8) { vx = fx * 5; vz = fz * 5; }
        if (moving && age() === HEAVE.land) {
          const u = c.heaved;
          strike(world, t.position, { radius: lerp(HEAVE.reach, u), cone: HEAVE.cone, damage: lerp(HEAVE.damage, u), push: lerp(HEAVE.push, u), lift: lerp(HEAVE.lift, u), crush: HEAVE.crush, dir: ahead });
          must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/heave")), position: t.position, quaternion: og.transform.fromHeading(c.facing), scale: 0.75 + 0.55 * u, seed: tick, priority: 4 }));
          Object.assign(c, { pushed: tick, weight: 0, shield: Math.min(SHIELD.full, c.shield + 12) });
          og.assert.reachable("the weight is given back");
        }
        if (age() >= HEAVE.end) enter(Act.Move);
        break;
      }
      case Act.Dash: {
        const pace = age() < DASH.ticks ? 1 : Math.max(0, 1 - (age() - DASH.ticks) / 6);
        vx = fx * DASH.speed * pace; vz = fz * DASH.speed * pace;
        if (moving && age() < DASH.ticks && age() % 4 === 2) { strike(world, { x: t.position.x + fx * 0.8, y: 0, z: t.position.z + fz * 0.8 }, { radius: DASH.reach, cone: 0, damage: DASH.damage, push: DASH.push, lift: DASH.lift, dir: ahead }); c.pushed = tick; }
        if (age() >= DASH.end) enter(Act.Move);
        break;
      }
      case Act.Throw:
        if (moving && age() === THROW.release) hurl(world, { x: t.position.x + fx * 0.3, y: t.position.y + 1.8, z: t.position.z + fz * 0.3 }, c.aimX, c.aimZ);
        if (age() >= THROW.end) enter(Act.Move);
        break;
      case Act.Signal: if (age() >= SIGNAL_TICKS) enter(Act.Move); break;
      case Act.Flinch: if (age() >= 18) enter(Act.Move); break;
      case Act.Broken: if (age() >= SHIELD.broken) { c.shield = SHIELD.back; enter(Act.Move); } break;
      case Act.Call: if (age() >= TOLLS.call + 40) enter(Act.Move); break;
      case Act.Fall: break;
    }
    const at = c.act as Act;
    // His torch lights the pitch he stands over.
    if (moving && tick % 10 === 0) strike(world, { x: t.position.x - fz * 0.4, y: 0, z: t.position.z + fx * 0.4 }, { radius: 0.05, damage: 0, burn: at === Act.Shove || at === Act.Heave || at === Act.Dash ? 0.01 : 0 });
    if (moving && at !== Act.Set && at !== Act.Broken) c.shield = Math.min(SHIELD.full, c.shield + SHIELD.regen * dt);
    if (moving && tick - c.hurtAt > CAPTAIN.breathAfter && health.value < health.max) must(world.set(k, og.Health, { value: Math.min(health.max, health.value + CAPTAIN.breath * dt) }));
    Object.assign(stand, { set: at === Act.Set, x: t.position.x, z: t.position.z, dx: fx, dz: fz });

    const busy = at !== Act.Move && at !== Act.Set;
    if (busy !== c.busy) {
      must(busy ? og.play.tagAdd(world, k, BUSY) : og.play.tagRemove(world, k, BUSY));
      c.busy = busy;
    }
    must(world.set(k, og.Transform, { quaternion: og.anim.turn(t.quaternion, c.facing, dt, at === Act.Move ? 14 : 26) }));
    const { velocity, grounded } = must(world.get(k, og.CharacterController));
    const walks = at === Act.Move || at === Act.Set;
    for (const foot of ["captain/leftFoot", "captain/rightFoot"]) must(world.set(world.find(foot)!, og.FootLock, { weight: grounded && walks ? 1 : 0 }));
    must(world.set(k, og.CharacterController, { move: { x: vx, y: 0, z: vz } }));
    const [speed = 0, , carry = 1, set = 0] = must(world.get(k, og.AnimationGraph)).params;
    const pace = walks ? Math.round(og.anim.gaitSpeed(speed, velocity, dt, 60, 1) * 20) / 20 : 0;
    const toward = (from: number, to: number, step: number) => from + Math.max(-step, Math.min(step, to - from));
    must(og.anim.setParams(world, k, { speed: pace, action: walks ? Act.Move : at, carry: toward(carry, walks || at === Act.Flinch ? 1 : 0, 0.2), set: toward(set, at === Act.Set ? 1 : at === Act.Dash ? 0.7 : 0, 0.25) }));
    if (moving) hold(world, at, age(), dt);
    // Planted with the reserve, the banner is off his back; he meets the
    // Bellbreaker without it, and it is furled while the camera is close on him.
    const planted = stand.line > 0 && tick < stand.until;
    const banner = world.find("captain/banner")!;
    const flown = must(world.get(banner, og.Transform)).scale.x, { distance, pull } = must(world.get(k, og.OrbitCamera));
    const size = planted || stand.duel ? 0.001 : Math.max(0.001, toward(flown, distance - pull < (flown > 0.5 ? 3.6 : 4.4) ? 0.001 : 1, 0.1));
    if (flown !== size) {
      must(world.set(banner, og.Transform, { scale: { x: size, y: size, z: size } }));
      must(world.set(world.find("captain/banner/cloth")!, og.Cloth, { visible: size === 1 }));
    }
    must(world.set(k, Captain_, c));
  },
);

export function captainFacts(world: World) {
  const k = world.find("captain");
  if (k === null) return {};
  const p = must(world.get(k, og.Transform)).position, c = must(world.get(k, Captain_));
  return { captainX: Number(p.x.toFixed(2)), captainY: Number(p.y.toFixed(2)), captainZ: Number(p.z.toFixed(2)), captainHp: Math.round(must(world.get(k, og.Health)).value), shield: Math.round(c.shield), weight: Number(c.weight.toFixed(1)), act: c.act, press: must(world.resource(Stand)).press };
}
