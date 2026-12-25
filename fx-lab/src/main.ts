// Every effect of a row before a chequered wall, replayed; `row:<ids>` picks them.
import { defineSystem, og } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";
import { hud } from "./hud.tsx";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}
let row: string[] = [];
let from = 0;
/** How many of a row's first effect play at once, four high; below 0: the row, side by side. */
let crowd = -1;
let sun: Entity | null = null;
/** Whom a `seek-` effect's particles fly to: he walks round it. */
let taker: Entity | null = null;
/** What an effect of the row is drawn over instead of being in the scene: the 2D sprite order. */
let layered = false;
/** By column, whom a `body-` effect is on. */
let bodies: (Entity | null)[] = [];
const PERIOD = 100;

const column = (i: number) => (i - (row.length - 1) / 2) * 3.2;

const walk = defineSystem("Walk", { writes: [og.Transform] }, (_q, _time, world) => {
  if (!taker) return;
  const a = (world.tick - from) * 0.035;
  must(world.set(taker, og.Transform, { position: { x: Math.cos(a) * 2.3, y: 2 + Math.sin(a * 0.7) * 0.6, z: Math.sin(a) * 1.2 } }));
});

const replay = defineSystem("Replay", { writes: [og.Vfx, og.Transform, og.Parent] }, (_q, _time, world) => {
  if ((world.tick - from) % PERIOD !== 0) return;
  for (let i = 0; i < crowd; i++) {
    const across = Math.ceil(crowd / 4);
    const at = { x: (Math.floor(i / 4) - (across - 1) / 2) * 1.75, y: 0.6 + (i % 4) * 0.85, z: ((i * 7) % 5) * 0.35 - 0.3 };
    must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, row[0]!)), seed: i + 1, position: at }));
  }
  if (crowd >= 0) return;
  row.forEach((id, i) => {
    const on = bodies[i];
    must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, id)), seed: 1, push: 1, ...(layered ? { layered, layer: 0 } : {}), ...(taker ? { particleTarget: taker } : {}), ...(on ? { parent: on } : { position: pool ?? { x: column(i), y: 1.7, z: 0 } }) }));
  });
});

function box(world: World, at: [number, number, number], size: [number, number, number], tone: [number, number, number], solid = false): Entity {
  const e = must(world.spawn({ position: { x: at[0], y: at[1], z: at[2] } }));
  must(world.insert(e, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: size[0], height: size[1], depth: size[2] })),
    material: must(og.render.standardMaterial(world, { color: { r: tone[0], g: tone[1], b: tone[2] }, roughness: 0.8 })),
    castShadow: solid,
  }));
  return e;
}

/** A block effects meet. */
function wall(world: World, at: [number, number, number], size: [number, number, number], turn: number) {
  const e = box(world, at, size, [0.5, 0.48, 0.45], true);
  must(world.set(e, og.Transform, { quaternion: og.transform.fromHeading(turn) }));
  must(world.insert(e, og.Collider, { shape: "box", size: { x: size[0], y: size[1], z: size[2] } }));
}

/** Crates for a `push-` effect to throw about, and flags for its wind. */
function yard(world: World) {
  for (let i = 0; i < 9; i++) {
    const s = 0.34;
    const e = box(world, [((i % 5) - 2) * 0.75, 0.2 + Math.floor(i / 5) * 0.4, 0.5 - Math.floor(i / 5) * 0.9], [s, s, s], [0.5, 0.33, 0.17]);
    must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: 6 }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: s, y: s, z: s } }));
  }
  for (const x of [-2.6, 2.6]) {
    const e = must(world.spawn({ position: { x, y: 2.6, z: -0.6 } }));
    must(world.insert(e, og.Cloth, { material: must(og.render.standardMaterial(world, { color: { r: 0.55, g: 0.08, b: 0.07 }, roughness: 0.9, side: "double" })), columns: 8, rows: 12, spacing: 0.12, drag: 0.8, lift: 0.3, density: 0.3 }));
  }
}

/** A closed room by a sunlit yard, far from the stage, with dust on the floor and against both sides of a wall. `lit`: a lamp makes the inside the bright side. */
function room(world: World, view: string, lit: boolean, dust: boolean) {
  const X = 60, T = 0.12, grey: [number, number, number] = [0.6, 0.58, 0.55];
  box(world, [X, -0.1, 0], [40, 0.2, 40], grey, true);
  box(world, [X - 3, 1.5, 0], [T, 3, 6], grey, true); box(world, [X + 3, 1.5, 0], [T, 3, 6], grey, true);
  box(world, [X, 1.5, -3], [6, 3, T], grey, true); box(world, [X, 1.5, 3], [6, 3, T], grey, true); box(world, [X, 3, 0], [6.2, T, 6.2], grey, true);
  const cam = must(world.resource(og.Camera));
  const inside = view === "in";
  cam.position = inside ? { x: X + 1.6, y: 1.6, z: 2.4 } : { x: X - 8, y: 1.8, z: 4.5 };
  cam.quaternion = og.transform.lookAt(cam.position, inside ? { x: X - 1.8, y: 0.7, z: -1.5 } : { x: X - 3, y: 1, z: 0 });
  cam.fov = 60;
  if (lit) {
    const lamp = must(world.spawn({ position: { x: X + 1.5, y: 2.5, z: 0 } }));
    must(world.insert(lamp, og.PointLight, { intensity: 14, distance: 12, castShadow: true }));
    must(world.resource(og.Environment)).intensity = 0.02;
    must(world.set(sun!, og.DirectionalLight, { intensity: 0.02 }));
  }
  if (!dust) return;
  hang = { X, side: inside ? 1 : -1 };
}

/** Still water far from the stage, where the row plays instead. */
let pool: { x: number; y: number; z: number } | null = null;
function lake(world: World) {
  pool = { x: -80, y: 0, z: 0 };
  box(world, [-80, -3, 0], [40, 0.2, 40], [0.45, 0.4, 0.3]);
  const e = must(world.spawn({ position: pool }));
  must(world.insert(e, og.Water, { depth: 3 }));
  must(world.insert(e, og.Lake, { size: { x: 40, y: 40 }, exposure: 0.1 }));
  must(world.resource(og.RenderSettings)).sky = true;
  const cam = must(world.resource(og.Camera));
  cam.position = { x: -80, y: 3.4, z: 10 };
  cam.quaternion = og.transform.lookAt(cam.position, { x: -80, y: 0.2, z: 0 });
}

/** Where `dust` hangs its puffs. */
let hang = { X: 0, side: 1 };
function dust(world: World) {
  const { X, side } = hang;
  const asset = must(og.load.vfx(world, "base/room-dust")), turn = og.transform.fromHeading(Math.PI / 2);
  // On the floor; against the thin wall at the other side of which it is as bright as here it is dark.
  must(og.vfx.spawn(world, { asset, seed: 3, position: { x: X - 3 + side * 1.6, y: 0.15, z: 0 }, quaternion: turn }));
  must(og.vfx.spawn(world, { asset, seed: 5, position: { x: X - 3 + side * 0.2, y: 1.2, z: 0 }, quaternion: turn }));
}

/** Near enough to see what a few hand-sized pieces do. */
function near(world: World, z: number, y: number) {
  const cam = must(world.resource(og.Camera));
  cam.position = { x: 0, y: y + 0.25, z };
  cam.quaternion = og.transform.lookAt(cam.position, { x: 0, y, z: 0 });
}

/** A knight walking on the spot with his sword (a model of its own in his hand). */
function knight(world: World, x: number): Entity {
  const anim = must(og.load.animation(world, "base/models/knight"));
  const e = must(world.instantiate(must(og.load.gltf(world, "base/models/knight")), { position: { x, y: 0, z: 0 }, quaternion: og.transform.fromHeading(0.5) }));
  must(world.insert(e, og.Skeleton, { asset: anim.skeleton, rootMotion: "off" }));
  must(world.insert(e, og.AnimationPlayer, { clip: anim.clips.find((c) => c.name === "Walk_Fight_Forward")!.clip, loop: true }));
  const w = must(world.instantiate(must(og.load.gltf(world, "base/models/sword")), { parent: e }));
  must(world.insert(w, og.BoneAttachment, { bone: "RightHand", inheritScale: false }));
  must(world.set(w, og.Transform, { position: { x: -0.02, y: 0.08, z: 0.42 }, quaternion: { x: -0.5, y: -0.5, z: 0.5, w: 0.5 }, scale: { x: 0.56, y: 0.56, z: 0.56 } }));
  return e;
}

export default og.game({
  // FXLAB_PIXELS
  systems: [walk, replay],
  start(world) {
    // What moves the air, bodies or fog needs its records before a system plays it.
    for (const id of ["push-blast", "push-gust", "push-pull", "fog-burst", "contact-laser", "water-blast", "water-dash", "water-rise"]) must(og.load.vfx(world, `base/${id}`));
    const rs = must(world.resource(og.RenderSettings));
    rs.autoExposure = false;
    rs.sky = false;
    must(world.resource(og.Environment)).intensity = 0.6;
    const cam = must(world.resource(og.Camera));
    cam.position = { x: 0, y: 1.8, z: 10.5 };
    cam.quaternion = og.transform.lookAt(cam.position, { x: 0, y: 1.7, z: 0 });
    cam.fov = 45;
    sun = must(world.spawn({ quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.4, y: -0.8, z: -0.6 }) }));
    must(world.insert(sun, og.DirectionalLight, { intensity: 1.6, castShadow: true }));
    const floor = box(world, [0, -0.1, 0], [30, 0.2, 14], [0.16, 0.17, 0.19]);
    must(world.insert(floor, og.Collider, { shape: "box", size: { x: 30, y: 0.2, z: 14 } }));
    for (let x = 0; x < 40; x++) for (let y = 0; y < 12; y++) {
      box(world, [(x - 19.5) * 0.5, y * 0.5 + 0.25, -2], [0.5, 0.5, 0.2], (x + y) % 2 ? [0.5, 0.45, 0.38] : [0.07, 0.09, 0.13]);
    }
    // In front of the effects: what bends behind must not smear these.
    for (let i = 0; i < 5; i++) box(world, [(i - 2) * 3.2 + 0.45, 1.5, 1.2], [0.12, 3, 0.12], [0.75, 0.16, 0.08]);
  },
  commands: {
    room: (world, args) => { crowd = 0; room(world, String(args[0]), args[1] === "lamp", args[2] !== "bare"); },
    dust: (world) => dust(world),
    // The row's stage with nothing playing on it: what its effects are timed against.
    still: () => { crowd = 0; },
    once: (world, args) => { crowd = 0; if (Number(args[1] ?? 1)) must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, String(args[0]))), seed: 1, position: { x: 0, y: 2, z: 0.5 } })); },
    crowd: (world, args) => { row = [String(args[0])]; crowd = Number(args[1] ?? 20); from = world.tick + 1; if (args[2]) near(world, Number(args[2]), 1.9); },
    hud: (world, args) => { crowd = 0; hud(world, String(args[0])); },
    // A 2D game drawn 90 pixels high, 20 to a metre; `pixels:loose` leaves what moves between them.
    pixels: (world, args) => { layered = true; const cam = must(world.resource(og.Camera)); cam.orthographic = true; cam.height = 4.5; cam.position = { x: 0, y: 1.7, z: 10 }; cam.quaternion = { x: 0, y: 0, z: 0, w: 1 };
      Object.assign(must(world.resource(og.Stylise)), { pixelHeight: 90, pixelSnap: args[0] !== "loose" }); },
    flat: () => { layered = true; },
    calm: (world) => { must(og.render.setDisplay(world, { reduceFlashing: true })); },
    row: (world, args) => { row = args.map(String); from = world.tick + 1; bodies = row.map((id, i) => (id.includes("/body-") || id === "base/none" ? knight(world, column(i)) : null)); row = row.filter((id) => id !== "base/none");
      if (bodies.some((b) => b) && bodies.length < 3) near(world, 5.2, 1.05);
      if (row.every((id) => id.includes("/debris-"))) near(world, 5.6, 1.0);
      if (row.some((id) => id.includes("/seek-"))) { taker = box(world, [2.3, 2, 0], [0.3, 0.3, 0.3], [0.2, 0.35, 0.75]); near(world, 6.5, 1.5); }
      // What a beam ends on, turned a little from it.
      if (row.some((id) => id.includes("/contact-"))) { wall(world, [1.9, 1.3, 0], [0.4, 2.6, 2.4], 0.45); near(world, 5.6, 1.3); }
      // A step across the mark's circle.
      if (row.some((id) => id.includes("/ground-"))) { wall(world, [1.3, 0.12, 0], [1, 0.24, 3.2], 0); near(world, 5, 0.6); }
      if (row.some((id) => id.includes("/water-"))) lake(world);
      if (row.some((id) => id.includes("/push-"))) { yard(world); near(world, 7.5, 1.3); }
    },
  },
});
