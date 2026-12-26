// The stage `og preview vfx` plays an effect on (vfx_preview.rs writes it to
// .og/vfx-preview/main.ts with its __NAMES__ filled in): a dark ground at
// dusk (or a grey one under an overcast day, `--stage day`), the effect at
// the origin, a camera the command places.
//
//   stage:measure   an unlit black ground and sky, no bloom or ambient light:
//                   only what the effect draws differs from the empty frame
//   stage:silhouette  the same against grey for dark absorbing media
//   stage:marks     a grey ground lit from straight above, a black sky, no
//                   bloom: what an effect of decals alone leaves on it
//                   differs from the empty frame
//   (what an effect does to the whole picture is off in all three: a flash
//   would measure as large as the view)
//   stage:show      the ground in metre squares, a moon (or the day's sun) and bloom, as a
//                   game would show it; a 2D game's (`--layered`) is a flat
//                   wall of the same squares behind the effect
//   eye:px:py:pz:tx:ty:tz:fov    the camera, looking from p at t
//   lift:<metres>   how far above the origin the next effects play (one whose
//                   origin is its centre is raised to stand on the ground)
//   effect:<asset id> the effect at the origin, replacing the last
//   add:x:z:<asset id>  another effect at (x, 0, z), keeping the others
//   clear           despawns them
import { defineSystem, og } from "@origingame/engine";
import type { Entity, GraphicsQuality, World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  // The command that runs this stage finds the mark and fails with the reason.
  if (!r.ok) throw new Error(`preview stage refused: ${r.reason}`);
  return r.value;
}
const DIM: string = "__DIM__";
const VARIANTS: Record<string, { layers?: number[]; params?: number[]; seed?: number; releaseTicks?: number; pivot?: [number, number] }> = __VARIANTS__;
const QUALITY: string = "__QUALITY__";
const CONTEXT: { motion: [number, number, number, number, number, number, number, number, number, number][]; sockets: boolean; layered?: boolean; stage?: string; enabled?: boolean; look?: string; scene?: string; position?: number[]; camera?: number[] | null; size?: number[]; quality?: string; engine?: string | null } = __CONTEXT__;
const VIEW_HEIGHT = __H__;
const VIEW_WIDTH = __W__;
const shown: Entity[] = [];
const moving = new Map<Entity, { start: number; x: number; y: number; z: number; target: Entity | null }>();
let lift = 0;
let measuring = false;
let ground: Entity | null = null;
let squares: Entity | null = null;
let floor: Entity | null = null;
let moon: Entity | null = null;
let contextReady = false;

function stage(world: World, mode: string): void {
  const cam = must(world.resource(og.Camera));
  const rs = must(world.resource(og.RenderSettings));
  const show = mode === "show";
  measuring = !show;
  if (show && contextReady) return;
  // A fading layer must not brighten the neutral stage or change the next layer's exposure.
  if (!show || (!CONTEXT.look && !CONTEXT.scene)) rs.autoExposure = false;
  // Grain changes every tick: over black it would measure the whole frame
  // as the effect. The show bundle keeps the project's authored grain.
  if (!show) must(world.resource(og.PostEffects)).filmGrain = 0;
  // A dusk shows what glows; a day shows what is lit (smoke, dust, debris,
  // marks), which a moon leaves near black.
  const day = show && CONTEXT.stage === "day";
  const marks = mode === "marks";
  const background = mode === "silhouette" ? 0.5 : 0;
  // Shown, the sky is the far ground's tone: no bright band above the horizon.
  cam.background = day ? { r: 0.1, g: 0.115, b: 0.135 } : show ? { r: 0.014, g: 0.02, b: 0.038 } : { r: background, g: background, b: background };
  rs.bloom = show;
  // Use the camera's background and plain lights, not og.Sky's sun.
  rs.sky = false;
  if (DIM === "2d") {
    cam.orthographic = true;
    cam.height = 10;
    cam.position = { x: 0, y: 0, z: 10 };
    return;
  }
  must(world.resource(og.Environment)).intensity = day ? 0.64 : show ? 1.2 : 0;
  if (ground !== null) world.despawn(ground);
  if (moon !== null) world.despawn(moon);
  if (squares !== null) world.despawn(squares);
  squares = null;
  const box = must(og.render.boxGeometry(world, {}));
  const tone = day ? 0.16 : show ? 0.12 : marks ? 0.5 : background;
  if (CONTEXT.layered && show) {
    const wall = { x: Math.SQRT1_2, y: 0, z: 0, w: Math.SQRT1_2 };
    ground = must(world.spawn({ position: { x: 0, y: 0, z: -1.1 } }));
    must(world.set(ground, og.Transform, { scale: { x: 200, y: 200, z: 0.1 } }));
    must(world.insert(ground, og.Mesh, { geometry: box, material: must(og.render.standardMaterial(world, { color: { r: tone * 0.5, g: tone * 0.5, b: tone * 0.55 }, unlit: true })), castShadow: false }));
    squares = metres(world, tone * 0.36, true);
    must(world.set(squares, og.Transform, { position: { x: 0, y: 0, z: -1 }, quaternion: wall }));
    if (CONTEXT.look && !contextReady) must(og.render.applyLook(world, must(og.load.look(world, CONTEXT.look))));
    if (QUALITY !== "") must(og.render.applyQuality(world, QUALITY as GraphicsQuality));
    contextReady = true;
    return;
  }
  // Measured, the ground is a sheet: the front view, level with it, sees it
  // edge on and so sees what the effect draws under it.
  const thick = show ? 0.5 : 0.02;
  ground = must(world.spawn({ position: { x: 0, y: -thick / 2, z: 0 } }));
  must(world.set(ground, og.Transform, { scale: { x: 200, y: thick, z: 200 } }));
  // Measured, the ground is unlit: it stops what falls on it and shows
  // no light. A decal lands on lit surfaces alone, so marks are measured on
  // a lit one.
  must(world.insert(ground, og.Mesh, { geometry: box, material: must(og.render.standardMaterial(world, { color: { r: tone, g: tone, b: tone + (show && !day ? 0.01 : 0) }, roughness: 0.85, unlit: !show && !marks })) }));
  // What bounces off colliders (debris, a contact) has a ground to meet.
  if (floor === null) {
    floor = must(world.spawn({ position: { x: 0, y: -0.5, z: 0 } }));
    must(world.insert(floor, og.Collider, { shape: "box", size: { x: 200, y: 1, z: 200 } }));
  }
  if (show) squares = metres(world, tone * 0.62);
  moon = null;
  if (day) {
    moon = must(world.spawn({ quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.35, y: -0.8, z: -0.5 }) }));
    must(world.insert(moon, og.DirectionalLight, { color: { r: 1, g: 0.95, b: 0.88 }, intensity: 0.5, castShadow: true }));
  } else if (show) {
    moon = must(world.spawn({ quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.3, y: -0.6, z: -0.6 }) }));
    must(world.insert(moon, og.DirectionalLight, { color: { r: 0.55, g: 0.6, b: 0.9 }, intensity: 0.35, castShadow: true }));
  } else if (marks) {
    moon = must(world.spawn({ quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0, y: -1, z: -0.001 }) }));
    must(world.insert(moon, og.DirectionalLight, { color: { r: 1, g: 1, b: 1 }, intensity: 0.33, castShadow: false }));
  }
  if (show && CONTEXT.enabled) {
    if (CONTEXT.look) must(og.render.applyLook(world, must(og.load.look(world, CONTEXT.look))));
    if (CONTEXT.scene) {
      if (ground !== null) world.despawn(ground);
      if (moon !== null) world.despawn(moon);
      if (squares !== null) world.despawn(squares);
      if (floor !== null) world.despawn(floor);
      ground = moon = squares = floor = null;
      must(world.instantiate(must(og.load.scene(world, CONTEXT.scene))));
    }
    if (QUALITY !== "") must(og.render.applyQuality(world, QUALITY as GraphicsQuality));
    contextReady = true;
  }
}

/** Every other square metre round the origin a little darker: the scale of what is drawn, and lines for a distortion to bend. */
function metres(world: World, tone: number, unlit = false): Entity {
  const HALF = 24;
  const positions: number[] = [];
  for (let x = -HALF; x < HALF; x++) {
    for (let z = -HALF; z < HALF; z++) {
      if ((x + z) % 2 !== 0) continue;
      positions.push(x, 0, z, x, 0, z + 1, x + 1, 0, z + 1, x, 0, z, x + 1, 0, z + 1, x + 1, 0, z);
    }
  }
  const e = must(world.spawn({ position: { x: 0, y: 0.002, z: 0 } }));
  must(world.insert(e, og.Mesh, {
    geometry: must(og.render.bufferGeometry(world, { positions: new Float32Array(positions) })),
    material: must(og.render.standardMaterial(world, { color: { r: tone, g: tone, b: tone }, roughness: 0.85, unlit })),
    castShadow: false,
  }));
  return e;
}

function view(world: World, a: number[]): void {
  if (DIM === "2d") return;
  const offset = CONTEXT.position ?? [0, 0, 0];
  a = CONTEXT.camera ?? a.map((value, i) => i < 6 ? value + offset[i % 3]! : value);
  const cam = must(world.resource(og.Camera));
  cam.position = { x: a[0]!, y: a[1]!, z: a[2]! };
  cam.quaternion = og.transform.lookAt(cam.position, { x: a[3]!, y: a[4]!, z: a[5]! });
  cam.fov = a[6]!;
  const reach = Math.hypot(a[0]! - a[3]!, a[1]! - a[4]!, a[2]! - a[5]!);
  if (CONTEXT.layered) {
    cam.orthographic = true;
    cam.height = 2 * reach * Math.tan((a[6]! * Math.PI) / 360);
    // Pixel art is judged at the size and on the grid the game draws it.
    const art = CONTEXT.look && !measuring && !CONTEXT.camera ? world.resource(og.ArtPixels) : null;
    if (art?.ok && art.value.unit > 0 && art.value.logicalHeight > 0) {
      const { unit, logicalHeight } = art.value;
      const on = (v: number) => Math.round(v * unit) / unit;
      cam.height = logicalHeight / unit;
      cam.position = { x: on(cam.position.x), y: on(cam.position.y), z: cam.position.z };
    }
  }
  cam.near = Math.max(0.05, reach * 0.02);
  cam.far = reach * 4 + 100;
}

function clear(world: World): void {
  moving.clear();
  for (const e of shown.splice(0)) world.despawn(e);
}

function play(world: World, path: string): void {
  clear(world);
  if (DIM === "2d") {
    const info = must(og.load.flipbook(world, path));
    const clip = info.clips[0]!;
    // Whole screen pixels per art pixel, the frame filling at most 80% of
    // the view (Camera.height 10 m over the view's height in pixels).
    const k = Math.max(1, Math.floor(Math.min((0.8 * VIEW_HEIGHT) / info.frameHeight, (0.8 * VIEW_WIDTH) / info.frameWidth)));
    const m = 10 / VIEW_HEIGHT;
    // The frame centred in the view: the entity stands at the pivot.
    const [px, py] = VARIANTS[path]!.pivot!;
    const w = info.frameWidth * k * m, h = info.frameHeight * k * m;
    const e = must(world.spawn({ position: { x: (px - 0.5) * w, y: (py - 0.5) * h, z: 0 } }));
    must(world.insert(e, og.Sprite, { texture: info.texture, width: w, height: h }));
    must(world.insert(e, og.Flipbook, { sheet: info.sheet, clip: clip.clip }));
    shown.push(e);
    return;
  }
  spawn(world, path, 0, lift, 0);
}

function spawn(world: World, path: string, x: number, y: number, z: number): void {
  const original = must(og.load.vfx(world, path));
  const variant = VARIANTS[path]!;
  const asset = variant.layers ? must(og.vfx.select(world, original, variant.layers)) : original;
  const at = CONTEXT.position ?? [0, 0, 0];
  const base = { x: at[0]! + x, y: at[1]! + y, z: at[2]! + z };
  const first = CONTEXT.motion[0];
  const initial = first ? pose(base, first) : null;
  const target = initial && CONTEXT.sockets ? must(world.spawn({ position: initial.end })) : null;
  if (target !== null) shown.push(target);
  const e = must(og.vfx.spawn(world, { asset, params: variant.params!, seed: variant.seed!, layered: CONTEXT.layered === true, screen: measuring ? 0 : 1, position: initial?.position ?? base, ...(initial ? { quaternion: initial.quaternion } : {}),
    ...(target !== null ? { trailTarget: target, beamTarget: target, particleTarget: target } : initial ? { trailAxis: initial.trailAxis } : {}) }));
  // Schedule on the instance clock, not the run's absolute command times.
  if (variant.releaseTicks !== undefined) {
    must(world.set(e, og.Vfx, { stopTick: world.tick + variant.releaseTicks }));
  }
  shown.push(e);
  if (first) moving.set(e, { ...base, start: world.tick, target });
}

function pose(base: { x: number; y: number; z: number }, [x, y, z, ax, ay, az, qx, qy, qz, qw]: typeof CONTEXT.motion[number]) {
  const position = { x: base.x + x, y: base.y + y, z: base.z + z };
  return { position, quaternion: { x: qx, y: qy, z: qz, w: qw }, trailAxis: { x: ax, y: ay, z: az }, end: { x: position.x + ax, y: position.y + ay, z: position.z + az } };
}

const move = defineSystem("PreviewMotion", { writes: [og.Transform, og.Vfx] }, (_q, _time, world) => {
  for (const [e, base] of moving) {
    const sample = CONTEXT.motion[world.tick - base.start];
    if (!sample || !world.alive(e)) continue;
    const { position, quaternion, trailAxis, end } = pose(base, sample);
    must(world.set(e, og.Transform, { position, quaternion }));
    if (base.target !== null) must(world.set(base.target, og.Transform, { position: end }));
    else must(world.set(e, og.Vfx, { trailAxis }));
  }
});

export default og.game({
  tick: 60,
  seed: 1,
  systems: CONTEXT.motion.length ? [move] : [],
  start: (world) => {
    if (QUALITY !== "") must(og.render.applyQuality(world, QUALITY as GraphicsQuality));
    stage(world, "show");
  },
  // Pixel art keeps its pixels, and a measured frame its edges: no temporal
  // antialiasing to soften either or to carry one view into the next.
  render: { antialias: DIM === "2d" ? "off" : "__ANTIALIAS__" },
  commands: {
    stage: (world, args) => stage(world, String(args[0])),
    eye: (world, args) => view(world, args.map(Number)),
    lift: (_world, args) => {
      lift = Number(args[0]);
    },
    effect: (world, args) => play(world, args.map(String).join(":")),
    variant: (world, args) => {
      const id = String(args[0]);
      VARIANTS[id] = JSON.parse(String(args[1]));
      play(world, id);
    },
    add: (world, args) => spawn(world, args.slice(2).map(String).join(":"), Number(args[0]), 0, Number(args[1])),
    clear: (world) => clear(world),
  },
});
