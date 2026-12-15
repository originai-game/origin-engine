// Sakura Shrine: stylized 3D courtyard showcasing live NPR Look switching
// (anime, cartoon, ink-comic, watercolor), deformable Cloth + WindMotor +
// SoftBody physics, dash ribbons, Beam channeling, SpringBone +
// SpringCollider, Equipment + ItemInstance, DoF + chromatic aberration, and
// koto/shamisen shrine audio.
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
  type World,
} from "@origingame/engine";

/** How many ticks a dash lasts. */
export const DASH_TICKS = 28;
// Stay left of the orb and stop before the raised dais. Four ticks to turn
// and accelerate, then the same braking ramp at the other end.
const DASH_X = -1.1, DASH_Z = -1.9;
const RAMP = 4;
const DASH_SPEED = Math.hypot(DASH_X, DASH_Z) * 60 / (DASH_TICKS - RAMP);
// Median backward toe speed during Sprint_Loop's first support on this rig.
const SPRINT_SPEED = 9.5;
export const LOOKS = ["anime", "cartoon", "ink-comic", "watercolor"] as const;
export type LookName = (typeof LOOKS)[number];

export const ShrineState = defineResource("ShrineState", {
  look: str(20, "anime"),
  lookChanges: u32(0),
  styleTicks: u32(0),
  bladeTicks: u32(0),
  equipped: u32(1),
  dashing: u32(0),
  dashTicks: u32(0),
  returning: u32(0),
  beamOn: u32(1),
  tipX: f32(),
  tipZ: f32(),
  clothMotion: f32(0),
  softCenterY: f32(0),
  steadyTicks: u32(),
  attackPower: f32(),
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

export function startShrine(world: World): void {
  // Golden spring daylight with soft warm rim lighting.
  const sun = must(world.spawn({
    name: "sun",
    quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.42, y: -0.62, z: -0.66 }),
  }));
  must(world.insert(sun, og.DirectionalLight, {
    color: { r: 1.0, g: 0.94, b: 0.88 },
    intensity: 2.35,
    castShadow: true,
    shadowDistance: 30,
  }));

  // Mossy stone shrine courtyard terrace + central stone walkway + low perimeter wall + distant hills.
  const grassMat = must(og.render.standardMaterial(world, { color: { r: 0.34, g: 0.56, b: 0.32 }, roughness: 0.88 }));
  const ground = must(world.spawn({ name: "shrine-ground", position: { x: 0, y: -0.25, z: 0 } }));
  must(world.insert(ground, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: 120, height: 0.5, depth: 120 })),
    material: grassMat,
    receiveShadow: true,
    castShadow: false,
  }));
  must(world.insert(ground, og.Collider, { shape: "box", size: { x: 120, y: 0.5, z: 120 } }));

  // Low mossy stone shrine wall framing the back & sides so the courtyard feels grounded.
  const wallMat = must(og.render.standardMaterial(world, { color: { r: 0.54, g: 0.55, b: 0.52 }, roughness: 0.88 }));
  const wallCapMat = must(og.render.standardMaterial(world, { color: { r: 0.25, g: 0.28, b: 0.32 }, roughness: 0.72 }));
  const walls: ReadonlyArray<readonly [string, number, number, number, number]> = [
    ["wall-back", 0, -14.5, 32, 0.7],
    ["wall-left", -15.5, -2.5, 0.7, 24],
    ["wall-right", 15.5, -2.5, 0.7, 24],
  ];
  for (const [name, x, z, w, d] of walls) {
    const wall = must(world.spawn({ name, position: { x, y: 0.75, z } }));
    must(world.insert(wall, og.Mesh, {
      geometry: must(og.render.boxGeometry(world, { width: w, height: 1.5, depth: d })),
      material: wallMat,
      receiveShadow: true,
    }));
    const cap = must(world.spawn({ name: `${name}-cap`, position: { x, y: 1.58, z } }));
    must(world.insert(cap, og.Mesh, {
      geometry: must(og.render.boxGeometry(world, { width: w + 0.25, height: 0.22, depth: d + 0.25 })),
      material: wallCapMat,
      receiveShadow: true,
    }));
  }

  // Rolling distant spring mountain ridge beyond the shrine wall.
  const hillMat = must(og.render.standardMaterial(world, { color: { r: 0.36, g: 0.48, b: 0.56 }, roughness: 0.94 }));
  const hills: ReadonlyArray<readonly [number, number, number, number, number]> = [
    [-22, -38, 18, 9, 14],
    [0, -44, 24, 13, 16],
    [24, -36, 19, 10, 14],
  ];
  for (let i = 0; i < hills.length; i++) {
    const [x, z, sx, sy, sz] = hills[i]!;
    const h = must(world.spawn({ name: `hill-${i}`, position: { x, y: sy * 0.2, z }, scale: { x: sx, y: sy, z: sz } }));
    must(world.insert(h, og.Mesh, {
      geometry: must(og.render.icosahedronGeometry(world, { radius: 1, detail: 2 })),
      material: hillMat,
      castShadow: false,
      receiveShadow: false,
    }));
  }

  const stoneMat = must(og.render.standardMaterial(world, { color: { r: 0.72, g: 0.7, b: 0.67 }, roughness: 0.82 }));
  const walkway = must(world.spawn({ name: "shrine-walkway", position: { x: 0, y: 0.02, z: -1 } }));
  must(world.insert(walkway, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: 4.4, height: 0.08, depth: 20 })),
    material: stoneMat,
    receiveShadow: true,
    castShadow: false,
  }));

  const daisMat = must(og.render.standardMaterial(world, { color: { r: 0.64, g: 0.62, b: 0.6 }, roughness: 0.78 }));
  const dais = must(world.spawn({ name: "shrine-dais", position: { x: 0, y: 0.08, z: -5.2 } }));
  must(world.insert(dais, og.Mesh, {
    geometry: must(og.render.cylinderGeometry(world, { radiusTop: 3.4, radiusBottom: 3.8, height: 0.16, radialSegments: 24 })),
    material: daisMat,
    receiveShadow: true,
    castShadow: false,
  }));

  // Commercial Meshy 7.1 crimson Torii gate framing the courtyard.
  const torii = must(og.load.gltf(world, "base/models/torii"));
  must(world.instantiate(torii, { name: "torii-gate", position: { x: 0, y: 0.06, z: -5.2 } }));

  // Procedural weeping cherry blossom trees surrounding the shrine.
  const sakura = must(og.load.gltf(world, "base/models/sakura-tree"));
  const trees: ReadonlyArray<readonly [number, number, number, number]> = [
    [-5.8, -5.6, 1.15, 0.3],
    [5.8, -5.4, 1.1, 1.8],
    [-6.6, 0.8, 1.0, 2.7],
    [6.4, 1.4, 1.05, 4.1],
    [-2.8, -10.5, 1.25, 0.9],
    [3.2, -10.2, 1.2, 3.3],
  ];
  for (let i = 0; i < trees.length; i++) {
    const [x, z, s, yaw] = trees[i]!;
    must(world.instantiate(sakura, {
      name: `sakura-${i}`,
      position: { x, y: 0, z },
      quaternion: og.transform.fromHeading(yaw),
      scale: { x: s, y: s, z: s },
    }));
  }

  // Traditional Toro stone lanterns flanking the walkway with warm point lights.
  const lantern = must(og.load.gltf(world, "base/models/stone-lantern"));
  const lanterns: ReadonlyArray<readonly [number, number]> = [
    [-3.1, -2.2],
    [3.1, -2.2],
    [-3.1, 2.6],
    [3.1, 2.6],
  ];
  for (let i = 0; i < lanterns.length; i++) {
    const [x, z] = lanterns[i]!;
    must(world.instantiate(lantern, { name: `lantern-${i}`, position: { x, y: 0, z } }));
    const glow = must(world.spawn({ name: `lantern-light-${i}`, position: { x, y: 1.4, z } }));
    must(world.insert(glow, og.PointLight, { color: { r: 1.0, g: 0.72, b: 0.36 }, intensity: 9, distance: 10 }));
  }

  // Rigged shrine heroine with a spring chain and a sash-height dash ribbon.
  const heroineAnim = must(og.load.animation(world, "base/models/heroine"));
  const heroineModel = must(og.load.gltf(world, "base/models/heroine"));
  const heroine = must(world.instantiate(heroineModel, {
    name: "heroine",
    position: { x: 0, y: 0.06, z: 0.5 },
    quaternion: og.transform.fromHeading(0),
  }));
  must(world.insert(heroine, og.Skeleton, { asset: heroineAnim.skeleton, rootMotion: "off" }));
  const idle = must(og.anim.libraryClip(world, { id: "base/anim/quaternius-ual/ual1-in-place#Idle_Loop", target: heroineAnim.skeleton }));
  const sprint = must(og.anim.libraryClip(world, { id: "base/anim/quaternius-ual/ual1-in-place#Sprint_Loop", target: heroineAnim.skeleton }));
  const graph = must(og.anim.graph(world, {
    clips: [idle, sprint], params: ["dash"],
    motions: {
      idle: { kind: "clip", clip: idle.name },
      dash: { kind: "clip", clip: sprint.name, speed: DASH_SPEED / SPRINT_SPEED },
    },
    layers: [{ name: "body", entry: "idle", states: [{ name: "idle", motion: "idle" }, { name: "dash", motion: "dash" }],
      transitions: [
        { from: "idle", to: "dash", conditions: [{ param: "dash", op: "eq", value: 1 }], fade: 0.07 },
        { from: "dash", to: "idle", conditions: [{ param: "dash", op: "eq", value: 0 }], fade: 0.14 },
      ],
    }],
  }));
  must(world.insert(heroine, og.AnimationGraph, { asset: graph }));
  const sash = must(world.spawn({ name: "sash", parent: heroine, position: { x: 0, y: 0.9, z: 0 } }));
  must(world.insert(sash, og.Trail, {
    lifetime: 0.26, widthStart: 0.28, widthEnd: 0.015, opacity: 0.75,
    color: { r: 3, g: 0.65, b: 1.2 }, colorEnd: { r: 0.6, g: 0.06, b: 0.35 },
  }));
  must(world.insert(heroine, og.SpringCollider, {
    skeleton: heroine,
    joint: 2,
    shape: "sphere",
    offset: { x: 0, y: 0.1, z: 0 },
    radius: 0.24,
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

  // RPG Attributes + Equipment + ItemInstance (celestial spirit blade slung at the obi sash).
  must(og.play.attrDefine(world, { entity: heroine, name: "attack", base: 10, min: 0, max: 200 }));
  const bladeModel = must(og.load.gltf(world, "base/models/spirit-blade"));
  const blade = must(world.instantiate(bladeModel, {
    name: "spirit-blade",
    parent: heroine,
    position: { x: -0.24, y: 0.96, z: 0.08 },
    quaternion: og.transform.fromAxisAngle({ x: 0.7, y: 0.15, z: -0.7 }, 1.15),
  }));
  must(world.insert(blade, og.Equipment, {
    slot: "weapon",
    attr: "attack",
    bonus: 15,
  }));
  must(og.inventory.equip(world, heroine, blade));
  must(world.resource(ShrineState)).attackPower = attackPower(world, heroine);
  must(world.insert(blade, og.ItemInstance, {
    durability: 100,
    maxDurability: 100,
    affix: "Sakura-Blessed",
    seed: 7,
  }));

  // Deformable Cloth vermilion shrine pennant fluttering beside the Torii pillar, driven by WindMotor.
  const clothMat = must(og.render.standardMaterial(world, {
    color: { r: 0.84, g: 0.14, b: 0.22 },
    roughness: 0.68,
    side: "double",
  }));
  const banner = must(world.spawn({ name: "shrine-banner", position: { x: -2.05, y: 3.15, z: -4.95 } }));
  must(world.insert(banner, og.Cloth, {
    columns: 6,
    rows: 13,
    spacing: 0.11,
    pins: 1,
    stiffness: 80000,
    bending: 0.02,
    damping: 0.92,
    drag: 0.2, // Wind has no effect with both aerodynamic coefficients at zero.
    wind: { x: 2.2, y: 0.2, z: 0.8 },
    gust: 0.8,
    material: clothMat,
  }));

  const breeze = must(world.spawn({ name: "wind-motor", position: { x: -4.5, y: 2.6, z: -5.0 } }));
  must(world.insert(breeze, og.WindMotor, { kind: "directional", radius: 12, strength: 8.5 }));

  // Deformable SoftBody spirit orb bouncing on the stone terrace.
  const orbMat = must(og.render.standardMaterial(world, {
    color: { r: 0.78, g: 0.9, b: 1.0 },
    emissive: { r: 0.35, g: 0.65, b: 1.0 },
    emissiveIntensity: 1.2,
    roughness: 0.18,
  }));
  const orb = must(world.spawn({ name: "spirit-orb", position: { x: 2.1, y: 1.65, z: -1.6 } }));
  must(world.insert(orb, og.SoftBody, {
    shape: "sphere",
    radius: 0.42,
    detail: 2,
    pressure: 1.4,
    stiffness: 65000,
    volumeStiffness: 75000,
    damping: 0.35,
    material: orbMat,
  }));

  // Celestial spirit Beam arching between the two front lanterns through the Torii court.
  const beam = must(world.spawn({
    name: "spirit-beam",
    position: { x: -3.1, y: 1.45, z: -2.2 },
  }));
  must(world.insert(beam, og.Beam, {
    end: { x: 3.1, y: 1.45, z: -2.2 },
    width: 0.085,
    color: { r: 14, g: 2, b: 8 },
    opacity: 0.85,
    segments: 12,
    jitter: 0.08,
    seed: 19,
    look: "emissive",
  }));

  // Drifting sakura blossom petals overhead.
  const petals = must(og.load.emitter(world, "base/fx/petals"));
  const canopyFx = must(world.spawn({ name: "sakura-petals", position: { x: 0, y: 4.8, z: -2.2 } }));
  must(world.insert(canopyFx, og.ParticleSystem, { emitter: petals, seed: 31, startTick: 0, stopTick: 0 }));

  // Commercial ElevenLabs shamisen/koto ambient theme.
  const theme = must(og.load.sound(world, "base/sounds/shrine-theme"));
  const music = must(world.spawn({ name: "shrine-music" }));
  must(world.insert(music, og.AudioSource, { sound: theme, bus: "music", loop: true, volume: 0.55, playing: true }));

  // Framing camera aimed at the heroine beneath the crimson Torii and sakura canopy.
  const focus = must(world.spawn({ name: "cam-focus", position: { x: 0, y: 1.45, z: -1.6 } }));
  must(world.insert(focus, og.OrbitCamera, {
    distance: 7.4,
    polar: 1.42,
    azimuth: 0.18,
    minDistance: 4,
    maxDistance: 14,
    smoothTime: 0.12,
  }));

  // Keyboard shortcuts for live play.
  must(og.input.defineAction(world, { name: "dash", label: "Dash", actionMap: "gameplay", bindings: [{ control: "Space" }] }));
  must(og.input.defineAction(world, { name: "cycleLook", label: "Cycle Look", actionMap: "gameplay", bindings: [{ control: "KeyL" }] }));
  must(og.input.defineAction(world, { name: "toggleBlade", label: "Spirit Blade", actionMap: "gameplay", bindings: [{ control: "KeyE" }] }));
  must(og.input.defineAction(world, { name: "toggleBeam", label: "Spirit Beam", actionMap: "gameplay", bindings: [{ control: "KeyB" }] }));
}

function applyStyle(world: World, lookName: string): void {
  const name = (LOOKS as readonly string[]).includes(lookName) ? lookName : "anime";
  const handle = must(og.load.look(world, `base/looks/${name}`));
  must(og.render.applyLook(world, handle));
  const st = must(world.resource(ShrineState));
  st.look = name;
  st.lookChanges += 1;
  st.styleTicks = 72;
  og.assert.reachable("stylized look switched", { look: name });
}

export const ShrineDirector = defineSystem(
  "ShrineDirector",
  {
    reads: [ShrineAction],
    writes: [
      ShrineState,
      og.Transform,
      og.AnimationGraph,
      og.Beam,
      og.Equipment,
      og.Model,
      og.MaterialStyle,
      og.Stylise,
      og.RenderSettings,
      og.PostEffects,
      og.Sky,
      og.Fog,
      og.Environment,
    ],
    access: {
      read: [og.Cloth, og.SoftBody],
      resources: [og.Input],
    },
  },
  (_q, time, world) => {
    const st = must(world.resource(ShrineState));
    if (st.look === "workshop") return;
    const heroine = named(world, "heroine");
    const blade = named(world, "spirit-blade");
    const beam = named(world, "spirit-beam");
    if (st.styleTicks) st.styleTicks--;
    if (st.bladeTicks) st.bladeTicks--;
    const equipped = st.equipped;

    function perform(action: string, value = "") {
      if (action === "look") {
        applyStyle(world, value);
      } else if (action === "dash" && !st.dashTicks) {
        st.dashing = 1;
        st.dashTicks = DASH_TICKS;
      } else if (action === "equip") {
        const on = value === "on" || (value === "" && st.equipped === 0);
        if (on === (must(world.get(blade, og.Equipment)).equippedBy === heroine)) return;
        must(on ? og.inventory.equip(world, heroine, blade) : og.inventory.unequip(world, blade));
        must(world.set(blade, og.Model, { visible: on }));
        st.equipped = on ? 1 : 0;
        st.attackPower = attackPower(world, heroine);
        og.assert.reachable("spirit blade toggled", { equipped: st.equipped });
      } else if (action === "beam") {
        const on = value === "on" || (value === "" && st.beamOn === 0);
        st.beamOn = on ? 1 : 0;
        must(world.set(beam, og.Beam, { opacity: on ? 0.85 : 0 }));
        og.assert.reachable("spirit beam toggled", { on: st.beamOn });
      }
    }

    for (const ev of world.events(ShrineAction)) perform(ev.action, ev.value);
    if (og.input.isActionJustPressed(world, "cycleLook")) {
      const idx = (LOOKS.indexOf(st.look as LookName) + 1) % LOOKS.length;
      perform("look", LOOKS[idx]!);
    }
    if (og.input.isActionJustPressed(world, "dash")) perform("dash");
    if (og.input.isActionJustPressed(world, "toggleBlade")) perform("equip");
    if (og.input.isActionJustPressed(world, "toggleBeam")) perform("beam");

    if (equipped !== st.equipped) st.bladeTicks = 120;

    // Alternate between the two marks without snapping back after a dash.
    const rotation = must(world.get(heroine, og.Transform)).quaternion;
    if (st.dashTicks > 0) {
      if (st.dashTicks === DASH_TICKS) must(og.anim.setParams(world, heroine, { dash: true }));
      st.dashTicks -= 1;
      const tick = st.returning ? st.dashTicks : DASH_TICKS - st.dashTicks;
      const near = Math.min(tick, DASH_TICKS - tick);
      const travel = near < RAMP ? near * near / (2 * RAMP) : near - RAMP / 2;
      const fraction = travel / (DASH_TICKS - RAMP);
      const t = tick <= DASH_TICKS / 2 ? fraction : 1 - fraction;
      const heading = math.atan2(DASH_X, DASH_Z) + (st.returning ? Math.PI : 0);
      must(world.set(heroine, og.Transform, {
        position: { x: DASH_X * t, y: 0.06, z: 0.5 + DASH_Z * t },
        quaternion: og.anim.turn(rotation, heading, time.scaledDt, 40),
      }));
      og.assert.reachable("heroine dashes along the walkway");
      if (st.dashTicks === 0) {
        st.dashing = 0;
        st.returning = 1 - st.returning;
        must(og.anim.setParams(world, heroine, { dash: false }));
      }
    } else if (Math.abs(rotation.y) > 0.0001) {
      must(world.set(heroine, og.Transform, { quaternion: og.anim.turn(rotation, 0, time.scaledDt, 16) }));
    }

    // Read the whole grid only four times a second. Compare with the first simulated tip.
    if (time.tick > 0 && time.tick % 15 === 0) {
      const points = must(og.physics.clothPoints(world, named(world, "shrine-banner")));
      const tip = points[points.length - 1]!;
      if (time.tick === 15) {
        st.tipX = tip.x;
        st.tipZ = tip.z;
      }
      st.clothMotion = Math.max(st.clothMotion, Math.hypot(tip.x - st.tipX, tip.z - st.tipZ));
      if (st.clothMotion > 0.05) og.assert.reachable("cloth banner flutters in wind");
    }
    // Require a quarter second at rest near the ground, not just a positive height in flight.
    if (time.scaledDt > 0) {
      const orb = must(world.get(named(world, "spirit-orb"), og.SoftBody));
      const y = orb.center.y;
      const steady = Math.abs(y - orb.radius) < 0.15 && Math.abs(y - st.softCenterY) < 0.002;
      st.steadyTicks = steady ? Math.min(15, st.steadyTicks + 1) : 0;
      st.softCenterY = y;
      if (st.steadyTicks === 15) og.assert.reachable("soft body spirit orb settles");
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
  equip: (world: World, [mode = ""]: readonly string[]) => {
    og.input.intent(world, ShrineAction, { action: "equip", value: mode });
  },
  beam: (world: World, [mode = ""]: readonly string[]) => {
    og.input.intent(world, ShrineAction, { action: "beam", value: mode });
  },
};

export function shrineFacts(world: World) {
  const st = must(world.resource(ShrineState));
  const heroine = named(world, "heroine");
  return {
    look: st.look,
    lookChanges: st.lookChanges,
    equipped: must(world.get(named(world, "spirit-blade"), og.Equipment)).equippedBy === heroine ? 1 : 0,
    dashing: st.dashing,
    beamOn: st.beamOn,
    clothMotion: Number(st.clothMotion.toFixed(3)),
    softCenterY: Number(st.softCenterY.toFixed(3)),
    attackPower: attackPower(world, heroine),
  };
}
