// Sakura Shrine gameplay: camera-relative movement and dash up the terraced
// mountain approach, BoneAttachment Spirit Blade slash & equip, Spirit Beam
// purification channeling, 3 Spirit Lantern seals unlocking the Honden sanctum,
// live NPR Look switching, and deterministic restart.
import {
  defineEvent,
  defineResource,
  defineSystem,
  f32,
  math,
  og,
  str,
  u32,
  type Entity,
  type Vector3,
  type World,
} from "@origingame/engine";
import { buildShrineGrounds, HONDEN_SEAL_POS, LAYER_BODIES, LAYER_CANOPY, LAYER_WORLD, SEAL_LANTERNS, sealFocus } from "./grounds.ts";
import { screens } from "./screens.ts";

export const VIEW = "third-person-3d";

/** Duration of a dash burst and its cooldown, in 60 Hz ticks. */
export const DASH_TICKS = 24;
export const DASH_COOLDOWN_TICKS = 38;
export const SLASH_TICKS = 26;
export const BEAM_DURATION_TICKS = 90;

const MOVE_SPEED = 5.4;
const DASH_SPEED = 11.4;
const SPRINT_CLIP_SPEED = 9.5;
// Backward sole speed on the retargeted heroine during stance, in m/s.
const JOG_CLIP_SPEED = 6.3;
const SLASH_CLEANSE_RANGE = 3.4;
const BEAM_CLEANSE_RANGE = 10.5;
const BEAM_CLEANSE_TICKS = 20;

const START_POS: Vector3 = { x: 0, y: 0.06, z: 5.2 };
const START_HEADING = Math.PI; // Facing -Z up the sando toward the Torii and Honden.

export const LOOKS = ["anime", "cartoon", "ink-comic", "watercolor"] as const;
export type LookName = (typeof LOOKS)[number];

export const ShrineState = defineResource("ShrineState", {
  look: str(20, "anime"),
  lookChanges: u32(0),
  styleTicks: u32(0),
  bladeTicks: u32(0),
  bannerTicks: u32(0),
  equipped: u32(1),
  attackPower: f32(25),
  facing: f32(START_HEADING),
  dashing: u32(0),
  dashTicks: u32(0),
  dashCooldown: u32(0),
  dashDirX: f32(0),
  dashDirZ: f32(-1),
  slashTicks: u32(0),
  beamOn: u32(0),
  beamTicks: u32(0),
  beamTarget: u32(99),
  beamCharge: u32(0),
  sealMask: u32(0),
  cleansed: u32(0),
  hondenOpen: u32(0),
  cleared: u32(0),
  elapsedTicks: u32(0),
  bestTicks: u32(0),
});

export const ShrineAction = defineEvent("ShrineAction", {
  action: str(16),
  value: str(24),
});

export function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function named(world: World, name: string): Entity {
  const e = world.find(name);
  if (e === null) throw new Error(`missing entity: ${name}`);
  return e;
}

function attackPower(world: World, heroine: Entity): number {
  const power = og.play.attrGet(world, heroine, "attack");
  if (power === null) throw new Error("missing heroine attack attribute");
  return power;
}

function playSfx(world: World, soundId: string, volume = 0.75): void {
  const sfx = must(og.load.sound(world, soundId));
  const e = world.find(`sfx/${soundId}`) ?? must(world.spawn({ name: `sfx/${soundId}` }));
  must(world.insert(e, og.AudioSource, { sound: sfx, bus: "sfx", loop: false, volume, playing: true }));
}

export function startShrine(world: World): void {
  buildShrineGrounds(world);

  // Rigged shrine heroine with spring ribbon, sash dash trail, and BoneAttachment Spirit Blade.
  const heroineAnim = must(og.load.animation(world, "base/models/heroine"));
  const heroineModel = must(og.load.gltf(world, "base/models/heroine"));
  const heroine = must(world.instantiate(heroineModel, {
    name: "heroine",
    position: START_POS,
    quaternion: og.transform.fromHeading(START_HEADING),
  }));
  must(world.insert(heroine, og.Collider, {
    shape: "capsule",
    radius: 0.32,
    height: 1.0,
    offset: { x: 0, y: 0.82, z: 0 },
    layers: LAYER_BODIES,
    mask: LAYER_WORLD,
  }));
  must(world.insert(heroine, og.CharacterController, {
    mass: 65,
    pushStrength: 350,
    stepHeight: 0.32,
    snapDistance: 0.38,
  }));
  must(world.insert(heroine, og.Skeleton, { asset: heroineAnim.skeleton, rootMotion: "off" }));

  const idle = must(og.anim.libraryClip(world, { id: "base/anim/quaternius-ual/ual1-in-place#Idle_Loop", target: heroineAnim.skeleton }));
  const jog = must(og.anim.libraryClip(world, { id: "base/anim/quaternius-ual/ual1-in-place#Jog_Fwd_Loop", target: heroineAnim.skeleton }));
  const sprint = must(og.anim.libraryClip(world, { id: "base/anim/quaternius-ual/ual1-in-place#Sprint_Loop", target: heroineAnim.skeleton }));
  const slash = must(og.anim.libraryClip(world, { id: "base/anim/quaternius-ual/ual1-in-place#Sword_Attack", target: heroineAnim.skeleton }));
  const cast = must(og.anim.libraryClip(world, { id: "base/anim/quaternius-ual/ual1-in-place#Spell_Simple_Shoot", target: heroineAnim.skeleton }));

  const graph = must(og.anim.graph(world, {
    clips: [idle, jog, sprint, slash, cast],
    params: ["speed", "slash", "cast"],
    motions: {
      idle: { kind: "clip", clip: idle.name },
      jog: { kind: "clip", clip: jog.name, speed: MOVE_SPEED / JOG_CLIP_SPEED },
      dash: { kind: "clip", clip: sprint.name, speed: DASH_SPEED / SPRINT_CLIP_SPEED },
      travel: { kind: "blend1d", param: "speed", children: [
        { motion: "idle", threshold: 0 },
        { motion: "jog", threshold: MOVE_SPEED },
        { motion: "dash", threshold: DASH_SPEED },
      ] },
      slash: { kind: "clip", clip: slash.name, looping: false },
      cast: { kind: "clip", clip: cast.name, looping: false },
    },
    layers: [{
      name: "body",
      entry: "travel",
      states: [
        { name: "travel", motion: "travel", gait: true },
        { name: "slash", motion: "slash", duration: SLASH_TICKS / 60 },
        { name: "cast", motion: "cast" },
      ],
      transitions: [
        { to: "slash", conditions: [{ param: "slash", op: "eq", value: 1 }], fade: 0.05 },
        { to: "cast", conditions: [{ param: "cast", op: "eq", value: 1 }], fade: 0.07 },
        { to: "travel", conditions: [{ param: "slash", op: "eq", value: 0 }, { param: "cast", op: "eq", value: 0 }], fade: 0.12 },
      ],
    }],
  }));
  must(world.insert(heroine, og.AnimationGraph, { asset: graph }));
  for (const bone of ["LeftFoot", "RightFoot"]) {
    const foot = must(world.spawn({ name: `heroine/${bone}`, parent: heroine }));
    must(world.insert(foot, og.FootLock, { skeleton: heroine, bone, groundReach: 0.28, pelvisDrop: 0.08, release: 0.06, maxDistance: 0.22 }));
  }

  const sash = must(world.spawn({ name: "sash", parent: heroine, position: { x: 0, y: 0.9, z: 0 } }));
  must(world.insert(sash, og.Trail, {
    lifetime: 0.28,
    widthStart: 0.28,
    widthEnd: 0.015,
    opacity: 0.78,
    color: { r: 3.0, g: 0.65, b: 1.2 },
    colorEnd: { r: 0.6, g: 0.06, b: 0.35 },
  }));

  must(world.insert(heroine, og.SpringCollider, {
    skeleton: heroine,
    joint: 2,
    shape: "sphere",
    offset: { x: 0, y: 0.1, z: 0 },
    radius: 0.22,
  }));
  const ribbonBone = must(world.spawn({ name: "heroine-spring", parent: heroine, position: { x: 0, y: 1.5, z: -0.1 } }));
  must(world.insert(ribbonBone, og.SpringBone, {
    skeleton: heroine,
    bone: "head_end",
    stiffness: 45,
    drag: 0.45,
    tailOffset: { x: 0, y: 0.08, z: -0.18 },
    wind: 0.35,
  }));

  // RPG Attributes + Equipment + ItemInstance (Spirit Blade held in RightHand via BoneAttachment).
  must(og.play.attrDefine(world, { entity: heroine, name: "attack", base: 10, min: 0, max: 200 }));
  const bladeModel = must(og.load.gltf(world, "base/models/spirit-blade"));
  const blade = must(world.instantiate(bladeModel, { name: "spirit-blade", parent: heroine }));
  must(world.insert(blade, og.BoneAttachment, { bone: "RightHand", inheritScale: false }));
  must(world.set(blade, og.Transform, {
    position: { x: 0.02, y: 0.04, z: 0.03 },
    quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, Math.PI * 0.5),
    scale: { x: 0.92, y: 0.92, z: 0.92 },
  }));
  must(world.insert(blade, og.Equipment, { slot: "weapon", attr: "attack", bonus: 15 }));
  must(og.inventory.equip(world, heroine, blade));
  must(world.resource(ShrineState)).attackPower = attackPower(world, heroine);
  must(world.insert(blade, og.ItemInstance, {
    durability: 100,
    maxDurability: 100,
    affix: "Sakura-Blessed",
    seed: 7,
  }));

  // The blade's imported +Y axis runs from the grip to its tip.
  const castBeam = must(world.spawn({ name: "spirit-beam", parent: blade }));
  must(world.insert(castBeam, og.Beam, {
    end: { x: 0, y: 1.2, z: 0 },
    width: 0.035,
    color: { r: 3, g: 11, b: 6 },
    opacity: 0,
    segments: 14,
    jitter: 0.012,
    seed: 19,
    look: "emissive",
  }));

  // Ambient shamisen/koto soundtrack.
  const theme = must(og.load.sound(world, "base/sounds/shrine-theme"));
  const music = must(world.spawn({ name: "shrine-music" }));
  must(world.insert(music, og.AudioSource, { sound: theme, bus: "music", loop: true, volume: 0.5, playing: true }));

  // Third-person camera rig attached to heroine, framing down the sando through the Torii to the Honden.
  must(og.rig.defineInput(world, VIEW));
  must(og.rig.attach(world, heroine, {
    view: VIEW,
    fov: 54,
    distance: 6.4,
    polar: 1.38,
    azimuth: 0.22,
    shoulder: { x: 0.45, y: 0 },
    eyeHeight: 1.15,
  }));
  must(world.set(heroine, og.OrbitCamera, {
    minDistance: 3.5,
    maxDistance: 10.5,
    minPolarAngle: 0.72,
    maxPolarAngle: 1.62,
    smoothTime: 0.1,
    collide: true,
    radius: 0.25,
    recoverTime: 0.2,
    collisionMask: LAYER_WORLD | LAYER_CANOPY,
    occludeFade: true,
  }));

  // Gameplay actions.
  must(og.input.defineAction(world, { name: "dash", label: "Dash", actionMap: "gameplay", bindings: [{ control: "Space" }] }));
  must(og.input.defineAction(world, { name: "slash", label: "Spirit Slash", actionMap: "gameplay", bindings: [{ control: "KeyJ" }, { control: "KeyF" }, { control: "mouse.left" }] }));
  must(og.input.defineAction(world, { name: "toggleBlade", label: "Spirit Blade", actionMap: "gameplay", bindings: [{ control: "KeyE" }] }));
  must(og.input.defineAction(world, { name: "toggleBeam", label: "Spirit Beam", actionMap: "gameplay", bindings: [{ control: "KeyB" }] }));
  must(og.input.defineAction(world, { name: "cycleLook", label: "Style", actionMap: "gameplay", bindings: [{ control: "KeyL" }] }));
}

function applyStyle(world: World, lookName: string): void {
  const name = (LOOKS as readonly string[]).includes(lookName) ? lookName : "anime";
  const handle = must(og.load.look(world, `base/looks/${name}`));
  must(og.render.applyLook(world, handle));
  const st = must(world.resource(ShrineState));
  st.look = name;
  st.lookChanges += 1;
  st.styleTicks = 78;
  og.assert.reachable("stylized look switched", { look: name });
}

function nearestUncleansed(world: World, pos: Vector3, sealMask: number, maxDist: number): number {
  let best = -1;
  let bestD = maxDist;
  for (const s of SEAL_LANTERNS) {
    if ((sealMask & (1 << s.index)) !== 0) continue;
    const d = Math.hypot(s.x - pos.x, s.y - pos.y, s.z - pos.z);
    if (d <= bestD) {
      const direction = { x: s.x - pos.x, y: sealFocus(s).y - (pos.y + 1.18), z: s.z - pos.z };
      const hit = must(og.physics.castRay(world, {
        origin: { x: pos.x, y: pos.y + 1.18, z: pos.z }, direction,
        maxDistance: Math.hypot(direction.x, direction.y, direction.z), filter: { mask: LAYER_WORLD },
      }));
      if (hit?.entity !== named(world, `seal-col-${s.index}`)) continue;
      bestD = d;
      best = s.index;
    }
  }
  return best;
}

function cleanseLantern(world: World, idx: number, tick: number): void {
  const st = must(world.resource(ShrineState));
  const bit = 1 << idx;
  if ((st.sealMask & bit) !== 0) return;
  st.sealMask |= bit;
  st.cleansed += 1;

  // Switch lantern glow from corrupted violet to warm golden-sakura and raise its purification beam.
  must(world.set(named(world, `seal-light-${idx}`), og.PointLight, {
    color: { r: 1.0, g: 0.78, b: 0.42 },
    intensity: 16,
    distance: 13,
  }));
  must(world.set(named(world, `seal-wisp-${idx}`), og.ParticleSystem, { visible: false, stopTick: tick }));
  must(world.set(named(world, `seal-burst-${idx}`), og.ParticleSystem, { visible: true, startTick: tick, stopTick: tick + 22 }));
  must(world.set(named(world, `seal-tether-${idx}`), og.Beam, { opacity: 0.72 }));
  playSfx(world, "base/sounds/cleanse-chime", 0.8);
  og.assert.reachable("lantern cleansed", { index: idx, cleansed: st.cleansed });

  if (st.cleansed === SEAL_LANTERNS.length && st.hondenOpen === 0) {
    st.hondenOpen = 1;
    st.bannerTicks = 150;
    // Disperse the tether beams together with the shattered Honden Spirit Seal.
    for (const s of SEAL_LANTERNS) {
      must(world.set(named(world, `seal-tether-${s.index}`), og.Beam, { opacity: 0 }));
    }
    must(world.set(named(world, "honden-seal"), og.Mesh, { visible: false }));
    must(world.set(named(world, "honden-burst"), og.ParticleSystem, { visible: true, startTick: tick, stopTick: tick + 34 }));
    must(world.set(named(world, "honden-light"), og.PointLight, {
      color: { r: 1.0, g: 0.85, b: 0.56 },
      intensity: 28,
      distance: 22,
    }));
    playSfx(world, "base/sounds/seal-open", 0.9);
    og.assert.reachable("honden seal opened");
  }
}

function resetShrineRun(world: World): void {
  const st = must(world.resource(ShrineState));
  const heroine = named(world, "heroine");
  const blade = named(world, "spirit-blade");

  must(world.set(heroine, og.Transform, {
    position: START_POS,
    quaternion: og.transform.fromHeading(START_HEADING),
  }));
  must(world.set(heroine, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
  must(world.set(heroine, og.OrbitCamera, { azimuth: 0.22, polar: 1.38, distance: 6.4 }));

  if (must(world.get(blade, og.Equipment)).equippedBy !== heroine) {
    must(og.inventory.equip(world, heroine, blade));
  }
  must(world.set(blade, og.Model, { visible: true }));
  must(world.set(named(world, "spirit-beam"), og.Beam, { opacity: 0 }));

  for (const s of SEAL_LANTERNS) {
    must(world.set(named(world, `seal-light-${s.index}`), og.PointLight, {
      color: { r: 0.68, g: 0.26, b: 1.0 },
      intensity: 13,
      distance: 11,
    }));
    must(world.set(named(world, `seal-wisp-${s.index}`), og.ParticleSystem, { visible: true, startTick: world.tick, stopTick: 0 }));
    must(world.set(named(world, `seal-burst-${s.index}`), og.ParticleSystem, { visible: false, stopTick: world.tick }));
    must(world.set(named(world, `seal-tether-${s.index}`), og.Beam, { opacity: 0 }));
  }

  must(world.set(named(world, "honden-seal"), og.Mesh, { visible: true }));
  must(world.set(named(world, "honden-burst"), og.ParticleSystem, { visible: false, stopTick: world.tick }));
  must(world.set(named(world, "honden-light"), og.PointLight, {
    color: { r: 1.0, g: 0.78, b: 0.44 },
    intensity: 10,
    distance: 16,
  }));

  st.equipped = 1;
  st.attackPower = attackPower(world, heroine);
  st.facing = START_HEADING;
  st.dashing = 0;
  st.dashTicks = 0;
  st.dashCooldown = 0;
  st.slashTicks = 0;
  st.beamOn = 0;
  st.beamTicks = 0;
  st.beamTarget = 99;
  st.beamCharge = 0;
  st.sealMask = 0;
  st.cleansed = 0;
  st.hondenOpen = 0;
  st.cleared = 0;
  st.elapsedTicks = 0;
  st.bannerTicks = 0;
  st.bladeTicks = 0;
  must(og.anim.setParams(world, heroine, { speed: 0, slash: false, cast: false }));
  screens.request(world, "go", "playing");
}

export const ShrineDirector = defineSystem(
  "ShrineDirector",
  {
    reads: [ShrineAction, og.Input, og.OrbitCamera],
    writes: [
      ShrineState,
      screens.Request,
      og.Transform,
      og.CharacterController,
      og.OrbitCamera,
      og.AnimationGraph,
      og.FootLock,
      og.Beam,
      og.Equipment,
      og.Parent,
      og.BoneAttachment,
      og.Model,
      og.Mesh,
      og.PointLight,
      og.ParticleSystem,
      og.AudioSource,
      og.MaterialStyle,
      og.Stylise,
      og.RenderSettings,
      og.PostEffects,
      og.Sky,
      og.Fog,
      og.Environment,
      og.PointerLock,
    ],
  },
  (_q, time, world) => {
    const st = must(world.resource(ShrineState));
    if (st.look === "workshop") return;
    const heroine = named(world, "heroine");
    const blade = named(world, "spirit-blade");
    const castBeam = named(world, "spirit-beam");

    // Gently rotate floating Honden spirit seal while active.
    if (st.hondenOpen === 0) {
      const seal = named(world, "honden-seal");
      const bob = 0.14 * math.sin(time.tick * 0.045);
      must(world.set(seal, og.Transform, {
        position: { x: HONDEN_SEAL_POS.x, y: HONDEN_SEAL_POS.y + bob, z: HONDEN_SEAL_POS.z },
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, time.tick * 0.025),
      }));
    }

    if (st.styleTicks) st.styleTicks -= 1;
    if (st.bladeTicks) st.bladeTicks -= 1;
    if (st.bannerTicks) st.bannerTicks -= 1;
    if (st.dashCooldown) st.dashCooldown -= 1;

    const top = screens.top(world);
    const playing = top === "playing" && time.scaledDt > 0;
    og.rig.pointerLock(world, VIEW, false);

    // Scenic camera framing on title vs active play.
    const camDist = top === "title" ? 7.2 : 6.2;
    const orbit = must(world.get(heroine, og.OrbitCamera));
    if (Math.abs(orbit.distance - camDist) > 0.02 && (top === "title" || st.elapsedTicks < 20)) {
      must(world.set(heroine, og.OrbitCamera, { distance: orbit.distance + (camDist - orbit.distance) * 0.14 }));
    }

    const equippedBefore = st.equipped;
    const dir = playing ? og.rig.move(world, heroine, VIEW) : { x: 0, y: 0, z: 0 };
    const steering = Math.hypot(dir.x, dir.z) > 0.15;

    function setEquipped(on: boolean): void {
      if (on === (must(world.get(blade, og.Equipment)).equippedBy === heroine)) return;
      must(on ? og.inventory.equip(world, heroine, blade) : og.inventory.unequip(world, blade));
      must(world.set(blade, og.Model, { visible: on }));
      st.equipped = on ? 1 : 0;
      st.attackPower = attackPower(world, heroine);
      og.assert.reachable("spirit blade toggled", { equipped: st.equipped });
    }

    function perform(action: string, value = ""): void {
      if (action === "look") {
        applyStyle(world, value);
      } else if (action === "restart") {
        resetShrineRun(world);
      } else if (action === "equip") {
        const on = value === "on" || (value === "" && st.equipped === 0);
        setEquipped(on);
      } else if (action === "dash" && st.dashTicks === 0 && st.dashCooldown === 0 && playing) {
        const heading = steering ? math.atan2(dir.x, dir.z) : st.facing;
        st.facing = heading;
        st.dashDirX = math.sin(heading);
        st.dashDirZ = math.cos(heading);
        st.dashing = 1;
        st.dashTicks = DASH_TICKS;
        st.dashCooldown = DASH_COOLDOWN_TICKS;
        st.beamOn = 0;
        st.beamTicks = 0;
        must(world.set(castBeam, og.Beam, { opacity: 0 }));
        playSfx(world, "base/sounds/dash-whoosh", 0.72);
        og.assert.reachable("heroine dashes");
      } else if (action === "slash" && st.slashTicks === 0 && playing) {
        if (st.equipped === 0) setEquipped(true);
        st.slashTicks = SLASH_TICKS;
        st.beamOn = 0;
        st.beamTicks = 0;
        must(world.set(castBeam, og.Beam, { opacity: 0 }));
        // Face nearest uncleansed lantern within slash reach for crisp game feel.
        const pos = must(world.get(heroine, og.Transform)).position;
        const targetIdx = nearestUncleansed(world, pos, st.sealMask, SLASH_CLEANSE_RANGE);
        if (targetIdx >= 0) {
          const s = SEAL_LANTERNS[targetIdx]!;
          st.facing = math.atan2(s.x - pos.x, s.z - pos.z);
        }
        og.assert.reachable("heroine slashes");
      } else if (action === "beam") {
        const on = value === "on" || (value === "" && st.beamOn === 0);
        st.beamOn = on ? 1 : 0;
        st.beamTicks = on ? BEAM_DURATION_TICKS : 0;
        st.beamCharge = 0;
        st.beamTarget = 99;
        if (!on) must(world.set(castBeam, og.Beam, { opacity: 0 }));
        og.assert.reachable("spirit beam toggled", { on: st.beamOn });
      }
    }

    for (const ev of world.events(ShrineAction)) perform(ev.action, ev.value);

    if (playing) {
      if (og.input.isActionJustPressed(world, "cycleLook")) {
        const idx = (LOOKS.indexOf(st.look as LookName) + 1) % LOOKS.length;
        perform("look", LOOKS[idx]!);
      }
      if (og.input.isActionJustPressed(world, "dash")) perform("dash");
      if (og.input.isActionJustPressed(world, "slash")) perform("slash");
      if (og.input.isActionJustPressed(world, "toggleBlade")) perform("equip");
      if (og.input.isActionJustPressed(world, "toggleBeam")) perform("beam");
    }

    if (equippedBefore !== st.equipped) st.bladeTicks = 120;

    if (!playing) {
      must(world.set(heroine, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
      must(og.anim.setParams(world, heroine, {
        speed: 0,
        slash: false,
        cast: false,
      }));
      return;
    }

    if (st.cleared === 0) st.elapsedTicks += 1;

    // Movement, dash, slash, and channeled Spirit Beam updates.
    const tr = must(world.get(heroine, og.Transform));
    const pos = tr.position;
    let vx = 0;
    let vz = 0;

    if (st.dashTicks > 0) {
      st.dashTicks -= 1;
      const frac = st.dashTicks / DASH_TICKS;
      const speed = DASH_SPEED * (0.55 + 0.45 * math.sin(frac * Math.PI));
      vx = st.dashDirX * speed;
      vz = st.dashDirZ * speed;
      if (st.dashTicks === 0) st.dashing = 0;
    } else if (st.slashTicks > 0) {
      st.slashTicks -= 1;
      if (st.slashTicks === SLASH_TICKS - 8) {
        const idx = nearestUncleansed(world, pos, st.sealMask, SLASH_CLEANSE_RANGE);
        if (idx >= 0) cleanseLantern(world, idx, time.tick);
      }
    } else if (st.beamOn === 1) {
      st.beamTicks = Math.max(0, st.beamTicks - 1);
      const targetIdx = nearestUncleansed(world, pos, st.sealMask, BEAM_CLEANSE_RANGE);
      let end: Vector3;
      if (targetIdx >= 0) {
        const s = SEAL_LANTERNS[targetIdx]!;
        st.facing = math.atan2(s.x - pos.x, s.z - pos.z);
        end = sealFocus(s);
        st.beamCharge = st.beamTarget === targetIdx ? st.beamCharge + 1 : 1;
        st.beamTarget = targetIdx;
        if (st.beamCharge >= BEAM_CLEANSE_TICKS) {
          cleanseLantern(world, targetIdx, time.tick);
          // Hand the light over to the tether instead of firing past the cleared lantern.
          st.beamTicks = 0;
          st.beamCharge = 0;
          st.beamTarget = 99;
        }
      } else {
        end = {
          x: pos.x + math.sin(st.facing) * 7.2,
          y: pos.y + 1.25,
          z: pos.z + math.cos(st.facing) * 7.2,
        };
        st.beamTarget = 99;
        st.beamCharge = 0;
      }
      must(world.set(castBeam, og.Transform, { position: { x: 0, y: st.equipped ? 1.08 : 0, z: 0 } }));
      must(world.set(castBeam, og.Beam, { end, opacity: 0.9 }));
      if (st.beamTicks === 0) {
        st.beamOn = 0;
        must(world.set(castBeam, og.Beam, { opacity: 0 }));
      }
    } else if (steering) {
      st.facing = math.atan2(dir.x, dir.z);
      vx = dir.x * MOVE_SPEED;
      vz = dir.z * MOVE_SPEED;
    }

    must(world.set(heroine, og.CharacterController, { move: { x: vx, y: 0, z: vz } }));
    must(world.set(heroine, og.Transform, {
      quaternion: og.anim.turn(tr.quaternion, st.facing, time.scaledDt, st.dashing ? 36 : 18),
    }));

    const controller = must(world.get(heroine, og.CharacterController));
    const previous = must(world.get(heroine, og.AnimationGraph)).params[0] ?? 0;
    const weight = controller.grounded && !st.dashing && !st.slashTicks ? 1 : 0;
    for (const bone of ["LeftFoot", "RightFoot"]) {
      must(world.set(named(world, `heroine/${bone}`), og.FootLock, { weight }));
    }
    must(og.anim.setParams(world, heroine, {
      speed: og.anim.gaitSpeed(previous, controller.velocity, time.scaledDt, 90, 1),
      slash: !st.dashing && st.slashTicks > 0,
      cast: !st.dashing && !st.slashTicks && st.beamOn === 1,
    }));

    // Entering the unsealed Honden veranda completes the vertical slice.
    if (st.hondenOpen === 1 && st.cleared === 0 && pos.z <= -16.8 && Math.abs(pos.x) <= 3.8 && pos.y >= 1.55) {
      st.cleared = 1;
      if (st.bestTicks === 0 || st.elapsedTicks < st.bestTicks) st.bestTicks = st.elapsedTicks;
      must(world.set(heroine, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
      og.assert.reachable("sanctum entered");
      screens.request(world, "go", "cleared");
    }
  },
);

export const shrineCommands = {
  look: (world: World, [name = "anime"]: readonly string[]) => {
    og.input.intent(world, ShrineAction, { action: "look", value: name });
  },
  dash: (world: World) => {
    og.input.intent(world, ShrineAction, { action: "dash", value: "" });
  },
  slash: (world: World) => {
    og.input.intent(world, ShrineAction, { action: "slash", value: "" });
  },
  equip: (world: World, [mode = ""]: readonly string[]) => {
    og.input.intent(world, ShrineAction, { action: "equip", value: mode });
  },
  beam: (world: World, [mode = ""]: readonly string[]) => {
    og.input.intent(world, ShrineAction, { action: "beam", value: mode });
  },
  restart: (world: World) => {
    og.input.intent(world, ShrineAction, { action: "restart", value: "" });
  },
};

export function shrineFacts(world: World) {
  const st = must(world.resource(ShrineState));
  const heroine = named(world, "heroine");
  const pos = must(world.get(heroine, og.Transform)).position;
  return {
    look: st.look,
    lookChanges: st.lookChanges,
    equipped: must(world.get(named(world, "spirit-blade"), og.Equipment)).equippedBy === heroine ? 1 : 0,
    dashing: st.dashing,
    beamOn: st.beamOn,
    cleansed: st.cleansed,
    hondenOpen: st.hondenOpen,
    cleared: st.cleared,
    attackPower: attackPower(world, heroine),
    heroY: Number(pos.y.toFixed(2)),
    heroZ: Number(pos.z.toFixed(2)),
  };
}
