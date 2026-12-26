// The quality bench: one street (a CC0 modular frontage, asphalt, street
// furniture), one room (sofa, table, pendant lamp on marble), one skinned
// courier walking, and a Chinese HUD, seen from fixed shots under one of
// three lights. Commands pick them, so every run of a script draws the same:
//
//   light:day | light:rain | light:interior    the lighting preset
//   shot:street | shot:courier | shot:portrait | shot:room
//   clip:walk | clip:jog | clip:jump | clip:idle
//   portrait_materials after loading: skin diffusion and hair on the named slots
//
//   og run tests/fixtures/quality-bench --commands "light:rain;shot:street;wait:2;screenshot:rain.png;wait:0.1;quit"
import { bool, defineResource, defineSystem, f32, og, str, u32 } from "@origingame/engine";
import type { Entity, Quaternion, Vector3, World } from "@origingame/engine";
import { mountHud } from "./hud.tsx";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/** What a run reads back (og.game's facts). */
export const Bench = defineResource("Bench", {
  light: str(16, "day"),
  shot: str(16, "street"),
  clip: str(16, "walk"),
  /** The first tick og.loading.idle answered true: the frames before it draw less than the scene. */
  idleTick: u32(0),
  idle: bool(false),
  /** How far the courier has walked along the pavement. */
  walked: f32(0),
});

/** The fixed shots: eye and target, a 50 mm-ish field of view. */
const SHOTS: Record<string, { eye: Vector3; target: Vector3; fov: number }> = {
  street: { eye: { x: 7.5, y: 1.7, z: 9 }, target: { x: -1, y: 4.5, z: -2 }, fov: 55 },
  courier: { eye: { x: 2.6, y: 1.45, z: 3.2 }, target: { x: 0, y: 1.0, z: 2.2 }, fov: 40 },
  portrait: { eye: { x: 0.95, y: 1.76, z: 1.57 }, target: { x: 0, y: 1.72, z: 1.2 }, fov: 31 },
  room: { eye: { x: 3.2, y: 1.5, z: 3.0 }, target: { x: 0, y: 0.8, z: -1 }, fov: 60 },
};
/** Where the room stands: apart from the street, so neither lights the other. */
const ROOM: Vector3 = { x: 0, y: 0, z: -60 };
/** The library clips the courier plays, by their `<model>#<clip>` IDs. */
const CLIPS: Record<string, string> = {
  idle: "base/anim/ual1#Idle_Loop",
  walk: "base/anim/ual1#Walk_Loop",
  jog: "base/anim/ual1#Jog_Fwd_Loop",
  jump: "base/anim/ual1#Jump_Start",
};
/** Walk_Loop's planted-foot speed on this rig, in m/s; the others scale from it. */
const SPEED: Record<string, number> = { idle: 0, walk: 1.4, jog: 3.2, jump: 0 };

function look(eye: Vector3, target: Vector3): Quaternion {
  return og.transform.lookAt(eye, target);
}

function material(world: World, tex: string) {
  const map = (k: string) => must(og.load.texture(world, `base/textures/${tex}-${k}`));
  return must(og.render.standardMaterial(world, { map: map("diff"), normalMap: map("nor"), roughnessMap: map("arm"), aoMap: map("arm"), metalnessMap: map("arm") }));
}

function slab(world: World, name: string, at: Vector3, size: Vector3, tex: string, repeat: number): Entity {
  const geometry = must(og.render.boxGeometry(world, { width: size.x, height: size.y, depth: size.z, uvRepeat: { x: repeat, y: repeat } }));
  const e = must(world.spawn({ name, position: at }));
  must(world.insert(e, og.Mesh, { geometry, material: material(world, tex), castShadow: true, receiveShadow: true }));
  return e;
}

function place(world: World, model: string, name: string, position: Vector3, heading = 0): Entity {
  return must(world.instantiate(must(og.load.gltf(world, `base/models/${model}`)), { name, position, quaternion: og.transform.fromHeading(heading) }));
}

function build(world: World): void {
  // The street: asphalt, a kerbed pavement of concrete tiles, the frontage behind it.
  slab(world, "road", { x: 0, y: -0.05, z: 4 }, { x: 40, y: 0.1, z: 8 }, "asphalt_02", 8);
  slab(world, "pavement", { x: 0, y: 0.05, z: -1.5 }, { x: 40, y: 0.1, z: 3 }, "concrete_tiles", 10);
  place(world, "frontage", "frontage", { x: 0, y: 0.1, z: -3.05 });
  for (const [i, x] of [-8, 0, 8].entries()) {
    place(world, "street_lamp_01", `lamp/${i}`, { x, y: 0.1, z: -0.4 });
    const bulb = must(world.spawn({ name: `lamp/${i}/light`, position: { x, y: 3.7, z: -0.1 } }));
    must(world.insert(bulb, og.SpotLight, { color: { r: 1, g: 0.78, b: 0.5 }, intensity: 0, distance: 14, angle: 1.0, penumbra: 0.6, castShadow: i === 1 }));
    must(world.set(bulb, og.Transform, { quaternion: look({ x, y: 3.7, z: -0.1 }, { x, y: 0, z: 0.5 }) }));
  }
  place(world, "fire_hydrant", "hydrant", { x: 3.5, y: 0.1, z: -0.6 });
  place(world, "metal_trash_can", "bin", { x: -3, y: 0.1, z: -2.2 });
  place(world, "modular_street_seating", "seat", { x: 5.5, y: 0.1, z: -2.1 });

  // The room: marble floor, plaster walls and ceiling, furniture and a pendant lamp.
  const r = (x: number, y: number, z: number): Vector3 => ({ x: ROOM.x + x, y: ROOM.y + y, z: ROOM.z + z });
  slab(world, "room/floor", r(0, -0.05, 0), { x: 8, y: 0.1, z: 8 }, "marble_tiles", 4);
  slab(world, "room/ceiling", r(0, 3.05, 0), { x: 8, y: 0.1, z: 8 }, "plastered_wall_04", 3);
  slab(world, "room/back", r(0, 1.5, -4), { x: 8, y: 3, z: 0.1 }, "plastered_wall_04", 3);
  slab(world, "room/left", r(-4, 1.5, 0), { x: 0.1, y: 3, z: 8 }, "plastered_wall_04", 3);
  slab(world, "room/right", r(4, 1.5, 0), { x: 0.1, y: 3, z: 8 }, "plastered_wall_04", 3);
  place(world, "Sofa_01", "room/sofa", r(0, 0, -2.8));
  place(world, "CoffeeTable_01", "room/table", r(0, 0, -1.2));
  place(world, "modern_ceiling_lamp_01", "room/pendant", r(0, 2.05, -1.2));
  const pendant = must(world.spawn({ name: "room/pendant/light", position: r(0, 2.2, -1.2) }));
  must(world.insert(pendant, og.PointLight, { color: { r: 1, g: 0.82, b: 0.6 }, intensity: 60, distance: 9, castShadow: true }));
  const window = must(world.spawn({ name: "room/window", position: r(3.9, 1.6, -1), quaternion: og.transform.fromHeading(-Math.PI / 2) }));
  must(world.insert(window, og.RectLight, { color: { r: 0.75, g: 0.85, b: 1 }, intensity: 8, width: 2, height: 1.4 }));

  // The courier, skinned, walking the pavement on the library's clips.
  const anim = must(og.load.animation(world, "base/models/character"));
  const body = place(world, "character", "courier", { x: -4, y: 0.1, z: 1.2 }, Math.PI / 2);
  must(world.insert(body, og.Skeleton, { asset: anim.skeleton, rootMotion: "off" }));
  const clips = Object.fromEntries(Object.entries(CLIPS).map(([k, id]) =>
    [k, must(og.anim.libraryClip(world, { id, target: anim.skeleton }))]));
  const graph = must(og.anim.graph(world, {
    clips: Object.values(clips),
    params: ["clip"],
    motions: Object.fromEntries(Object.entries(clips).map(([k, c]) => [k, { kind: "clip", clip: c.name }])),
    layers: [{
      name: "body", entry: "walk",
      states: Object.keys(CLIPS).map((k) => ({ name: k, motion: k })),
      transitions: Object.keys(CLIPS).map((k, i) => ({ to: k, conditions: [{ param: "clip", op: "eq", value: i }], fade: 0.15 })),
    }],
  }));
  must(world.insert(body, og.AnimationGraph, { asset: graph }));
}

/** The lighting presets: each sets the sun, sky, weather and lamps from scratch. */
function light(world: World, preset: string): void {
  must(og.render.applyQuality(world, "high"));
  const settings = must(world.resource(og.RenderSettings));
  settings.sky = true;
  settings.autoExposure = true;
  settings.screenSpaceReflections = true;
  settings.contactShadows = true;
  settings.ambientOcclusion = true;
  const day = must(world.resource(og.DayNight));
  day.enabled = true;
  day.speed = 0;
  // night: the rain's hour, lamps and exposure, dry (rain's control).
  day.start = preset === "day" ? 15.5 : preset === "rain" || preset === "night" ? 21.5 : 20;
  const weather = must(world.resource(og.Weather));
  weather.kind = preset === "rain" ? "rain" : "clear";
  weather.intensity = preset === "rain" ? 1 : 0;
  weather.change = 0.01;
  const state = must(world.resource(og.WeatherState));
  // Soaked at once: the bench measures a wet street, not how one gets wet.
  state.soakTime = preset === "rain" ? 0.1 : 120;
  state.puddleTime = preset === "rain" ? 0.5 : 600;
  state.puddleLimit = 0.6;
  for (const i of [0, 1, 2]) {
    const bulb = world.find(`lamp/${i}/light`);
    if (bulb !== null) must(world.set(bulb, og.SpotLight, { intensity: preset === "day" ? 0 : 900 }));
  }
}

function shot(world: World, name: string): void {
  const s = SHOTS[name] ?? SHOTS.street!;
  const offset = name === "room" ? ROOM : { x: 0, y: 0, z: 0 };
  const eye = { x: s.eye.x + offset.x, y: s.eye.y + offset.y, z: s.eye.z + offset.z };
  const target = { x: s.target.x + offset.x, y: s.target.y + offset.y, z: s.target.z + offset.z };
  const camera = must(world.resource(og.Camera));
  camera.position = eye;
  camera.quaternion = look(eye, target);
  camera.fov = s.fov;
}

/** The courier walks the pavement at its clip's speed, back and forth; the courier shot keeps pace. */
const Walk = defineSystem("Walk", { reads: [og.Transform], writes: [og.Transform, og.Camera, Bench] }, (_q, time, world) => {
  const bench = must(world.resource(Bench));
  const body = world.find("courier");
  if (body === null) return;
  bench.walked += (SPEED[bench.clip] ?? 0) * time.dt;
  // A 10 m beat, turning at each end.
  const lap = bench.walked % 20;
  const x = -4 + (lap < 10 ? lap : 20 - lap);
  must(world.set(body, og.Transform, { position: { x, y: 0.1, z: 1.2 }, quaternion: og.transform.fromHeading(lap < 10 ? Math.PI / 2 : -Math.PI / 2) }));
  if (bench.shot === "courier" || bench.shot === "portrait") {
    const s = SHOTS[bench.shot]!;
    const facing = bench.shot === "portrait" && lap >= 10 ? -1 : 1;
    const eye = { x: x + facing * s.eye.x, y: s.eye.y, z: s.eye.z };
    const camera = must(world.resource(og.Camera));
    camera.position = eye;
    camera.quaternion = look(eye, { x, y: s.target.y, z: s.target.z });
  }
});

const Ready = defineSystem("Ready", { reads: [], writes: [Bench] }, (_q, time, world) => {
  const bench = must(world.resource(Bench));
  if (!bench.idle && og.loading.idle(world)) {
    bench.idle = true;
    bench.idleTick = time.tick;
    og.loading.done(world);
  }
});

function setClip(world: World, clip: string): void {
  const bench = must(world.resource(Bench));
  bench.clip = clip in CLIPS ? clip : "walk";
  const body = world.find("courier");
  if (body !== null) must(og.anim.setParams(world, body, { clip: Object.keys(CLIPS).indexOf(bench.clip) }));
}

const ENV = (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env ?? {};
const ANTIALIAS = ENV.QB_AA === "off" || ENV.QB_AA === "fxaa" || ENV.QB_AA === "smaa" || ENV.QB_AA === "taa" ? ENV.QB_AA : "tier";
/** QB_WITHOUT=gi leaves the probes' light out of every lit shader, read at launch. */
const WITHOUT = ENV.QB_WITHOUT === "gi" ? (["gi"] as const) : [];

export default og.game({
  resources: [Bench],
  systems: [Walk, Ready],
  commands: {
    light: (world, [preset = "day"]) => { must(world.resource(Bench)).light = preset; light(world, preset); },
    shot: (world, [name = "street"]) => { must(world.resource(Bench)).shot = name; shot(world, name); },
    clip: (world, [name = "walk"]) => setClip(world, name),
    portrait_materials: world => {
      const info = must(og.load.gltfInfo(world, must(og.load.gltf(world, "base/models/character"))));
      const slot = (name: string) => {
        const material = info.materials[info.materialNames.indexOf(name)];
        if (material === undefined) throw new Error(`Missing courier material: ${name}`);
        return material;
      };
      must(og.render.updateMaterial(world, slot("MI_Superhero_Male"), { subsurface: 0.72 }));
      must(og.render.updateMaterial(world, slot("MI_Hair_1"), { hair: 1 }));
    },
    // Turns one term off to find what a frame owes to it: off:ssr | off:contact | off:ao | off:ssgi | off:fog.
    off: (world, [term = ""]) => {
      const settings = must(world.resource(og.RenderSettings));
      if (term === "ssr") settings.screenSpaceReflections = false;
      else if (term === "contact") settings.contactShadows = false;
      else if (term === "ao") settings.ambientOcclusion = false;
      else if (term === "ssgi") settings.screenSpaceGi = false;
      else if (term === "fog") settings.volumetricFog = false;
      else if (term === "bloom") settings.bloom = false;
      else throw new Error(`off: no term ${term}`);
    },
  },
  facts: (world) => {
    const b = world.resource(Bench);
    const w = world.resource(og.WeatherState);
    const q = must(world.resource(og.RenderSettings));
    return { ...(b.ok ? b.value : {}), ...(w.ok ? { wetness: w.value.wetness, puddles: w.value.puddles } : {}),
      quality: q.quality, cascades: q.shadowCascades, shadowScale: q.shadowMapScale, giRays: q.giRays,
      renderScale: og.render.display(world)?.renderScale ?? null };
  },
  start(world) {
    og.i18n.setLocale(world, "zh-CN");
    build(world);
    light(world, "day");
    shot(world, "street");
    setClip(world, "walk");
  },
  ui: mountHud,
  // The renderer reads these once, at launch: QB_AA=off|fxaa|smaa|taa (else the tier's TAA), QB_WITHOUT=gi.
  render: { antialias: ANTIALIAS, without: [...WITHOUT] },
});
