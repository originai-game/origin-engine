import { defineComponent, defineSystem, f32, og, type Entity, type Result, type Vector3, type World } from "@origingame/engine";
import { VALLEY, riverX } from "../lib/river.ts";

function must<T>(result: Result<T>): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

const ORIGIN = { x: 0, y: 0, z: 0 };
const VIEW = "first-person-3d";
const WALK = 2.6, EYE = 1.68, HALF = 0.9;

// The terrain layers of content/terrain/valley.ts, a bit each.
const MEADOW = 1, FLOOR = 2, GRAVEL = 4, ROCK = 8, MOSS = 16, SCREE = 32;

/** Where the walker stands and looks: x, z, heading and tilt in degrees (0 looks up the valley, + turns left), lens. */
const VIEWS: Record<string, readonly [number, number, number, number, number]> = {
  river: [22, 86, -10, 1, 58],
  lookout: [-65, 1, -57, -8, 62],
  wood: [-42.4, 60.2, -50, 1, 58],
};

function light(world: World) {
  Object.assign(must(world.resource(og.Season)), { enabled: true, start: 259, latitude: 47, speed: 0 });
  Object.assign(must(world.resource(og.DayNight)), { enabled: true, start: 9.1, speed: 0, azimuth: 100 });
  Object.assign(must(world.resource(og.Sky)), { haze: 1.1, altitude: 700, groundAlbedo: { r: 0.05, g: 0.07, b: 0.035 } });
  Object.assign(must(world.resource(og.Clouds)), { lowCoverage: 0.3, lowMix: 0.08, middleCoverage: 0.2, highCoverage: 0.35, seed: 6 });
  Object.assign(must(world.resource(og.Wind)), { direction: { x: 0.5, y: 0, z: 0.85 }, speed: 2.6, gust: 0.65, gustSize: 22 });
  Object.assign(must(world.resource(og.Fog)), {
    enabled: true, density: 0, heightDensity: 0.0025, height: 17, falloff: 0.2, anisotropy: 0.65,
    patches: 0.55, patchSize: 46, sky: 0.15, color: { r: 0.93, g: 0.94, b: 0.95 },
  });
  Object.assign(must(world.resource(og.GlobalIllumination)), { spacing: 2 });
  Object.assign(must(world.resource(og.PostEffects)), { vignette: true, vignetteIntensity: 0.16, vibrance: 0.08 });
  const sun = must(world.spawn({ name: "sun", position: ORIGIN }));
  must(world.insert(sun, og.DirectionalLight, { shadowDistance: 190 }));
}

function land(world: World) {
  const info = must(og.terrain.load(world, "base/terrain/valley"));
  const terrain = must(world.spawn({ name: "terrain", position: ORIGIN }));
  must(world.insert(terrain, og.Terrain, { data: info.data, moisture: 0.66, moisturePatches: 0.25, moisturePatchSize: 38, displacementDistance: 55 }));
  must(world.insert(terrain, og.RigidBody, { kind: "fixed" }));
  must(world.insert(terrain, og.Collider, { shape: "heightfield", mesh: info.geometry }));

  const country = must(og.terrain.load(world, "base/terrain/mountains"));
  const mountains = must(world.spawn({ name: "mountains", position: ORIGIN }));
  must(world.insert(mountains, og.Terrain, { data: country.data, displacementDistance: 0 }));

  const water = must(world.spawn({ name: "river", position: ORIGIN }));
  must(world.insert(water, og.Water, { caustics: 1.2, absorption: { r: 0.3, g: 0.115, b: 0.15 }, scattering: { r: 0.003, g: 0.0055, b: 0.0038 } }));
  must(world.insert(water, og.TerrainWater, { terrain }));
  return { data: info.data, far: country.data };
}

function stones(world: World, data: ReturnType<typeof land>["data"]) {
  const map = (part: string) => must(og.load.texture(world, `base/textures/boulder${part}`));
  const skin = { map: map(""), normalMap: map("#normal"), roughnessMap: map("#orm"), aoMap: map("#orm") };
  const shader = must(og.load.shader(world, "base/shaders/mossy-rock"));
  const stone = (moss: number, lichen: number) => {
    const material = must(og.render.shaderMaterial(world, shader, { ...skin, roughness: 1, normalScale: { x: 1.3, y: 1.3 } }));
    must(og.render.setShaderParam(world, material, "moss", [moss]));
    must(og.render.setShaderParam(world, material, "lichen", [lichen]));
    return material;
  };
  const washed = stone(0.28, 0.12), river = stone(0.62, 0.3), wood = stone(0.98, 0.35), scree = stone(0.35, 0.5);
  // Round by the water, broken under the cliffs.
  const round = (seed: number, x: number, y: number, z: number, detail = 3) =>
    must(og.render.rockGeometry(world, { seed, size: { x, y, z }, facets: 7, anisotropy: 0.25, ledges: 0, chips: 7, chipSize: 0.24, relief: 0.03, detail, crease: 1.1, physics: false }));
  const broken = (seed: number, x: number, y: number, z: number, detail = 3) =>
    must(og.render.rockGeometry(world, { seed, size: { x, y, z }, jointed: 0.35, ledges: 2, chips: 14, detail, physics: false }));

  const strew = (name: string, geometry: ReturnType<typeof round>, material: typeof river, density: number, rules: object) => {
    const cover = must(world.spawn({ name, position: ORIGIN }));
    must(world.insert(cover, og.GroundCover, {
      data, align: 0.6, tilt: 14, scaleJitter: 0.18, scaleSkew: 1.2, colorVariation: 0.25, seasonal: false, ...rules,
    }));
    must(world.insert(cover, og.CoverMesh, { geometry, material, density }));
  };
  // Cobbles over the gravel, thicker in drifts.
  for (const [i, seed] of [3, 14, 27].entries()) {
    strew(`cobbles-${i}`, round(seed, 0.27, 0.15, 0.22, 2), washed, 2.6, {
      layers: GRAVEL, seed: 40 + i, minScale: 0.35, maxScale: 1.7, patchSize: 5, patchThreshold: 0.34, sink: 0.05,
    });
  }
  // Stones a man could sit on, in the water and along it.
  for (const [i, seed] of [5, 19].entries()) {
    strew(`river-stones-${i}`, round(seed, 0.95, 0.62, 0.78), river, 0.085, {
      layers: GRAVEL | MEADOW, seed: 50 + i, waterDepthMin: -0.7, waterDepthMax: 1.4, waterDepthFade: 0.3,
      minScale: 0.45, maxScale: 1.7, patchSize: 13, patchThreshold: 0.42, sink: 0.18, footprint: 0.5, priority: 6,
    });
  }
  // Old boulders under the spruces, sunk and grown over.
  for (const [i, seed] of [8, 31].entries()) {
    strew(`wood-stones-${i}`, broken(seed, 1.25, 0.8, 1.05), wood, 0.016, {
      layers: FLOOR | MOSS, seed: 60 + i, waterDepthMax: -0.6, minScale: 0.35, maxScale: 2.1, patchSize: 22, patchThreshold: 0.4, sink: 0.24, footprint: 0.7, priority: 5,
    });
  }
  for (const [i, seed] of [12, 44].entries()) {
    strew(`scree-${i}`, broken(seed, 0.8, 0.5, 0.66), scree, 0.34, {
      layers: SCREE | ROCK, seed: 70 + i, slopeMax: 48, minScale: 0.3, maxScale: 2.6, scaleSkew: 1.8, sink: 0.14, align: 0.8,
    });
  }

  // The great ones that split the current: solid, each placed where the river is.
  const forms = [7, 23, 38, 52].map((seed) => must(og.render.rockGeometry(world, {
    seed, size: { x: 2.5, y: 1.75, z: 2.1 }, facets: 10, anisotropy: 0.3, ledges: 1, chips: 12, chipSize: 0.22, relief: 0.03, detail: 4, crease: 0.9,
  })));
  const rng = must(world.resource(og.Rng)).fork("boulders");
  let count = 0;
  for (let z = -330; z < 340; z += 6.5) {
    if (rng.next() < 0.42) continue;
    const group = 1 + Math.floor(rng.next() * 2.4), centre = (rng.next() * 2 - 1) * 7.5;
    for (let k = 0; k < group; k++) {
      const at = { x: riverX(z) + centre + (rng.next() - 0.5) * 5, y: 0, z: z + (rng.next() - 0.5) * 5 };
      const scale = 0.5 + rng.next() ** 2.2 * 1.15, turn = rng.next() * Math.PI * 2;
      const ground = must(og.terrain.sample(world, { data, x: at.x, z: at.z }));
      const rock = must(world.spawn({ name: `boulder-${++count}`, position: { x: at.x, y: ground.height - 0.72 * scale, z: at.z } }));
      must(world.set(rock, og.Transform, { quaternion: og.transform.fromHeading(turn), scale: { x: scale, y: scale * (0.85 + rng.next() * 0.3), z: scale } }));
      const geometry = forms[Math.floor(rng.next() * forms.length)]!;
      must(world.insert(rock, og.Mesh, { geometry, material: river }));
      must(world.insert(rock, og.RigidBody, { kind: "fixed" }));
      must(world.insert(rock, og.Collider, { shape: "convex", mesh: geometry }));
    }
  }
}

function plants(world: World, { data, far }: ReturnType<typeof land>) {
  must(world.instantiate(must(og.load.scene(world, "base/scatter/wood")), { name: "woods", position: ORIGIN }));
  const model = (name: string) => must(og.load.gltf(world, `base/models/${name}`));
  const grow = (name: string, rules: object) => {
    const cover = must(world.spawn({ name, position: ORIGIN }));
    must(world.insert(cover, og.GroundCover, { data, ...rules }));
    return cover;
  };

  // The wood goes on over the hills beyond.
  must(world.insert(grow("far-woods", { data: far, layers: 1, minScale: 1, maxScale: 1.75, scaleSkew: 0.4, slopeMax: 46, colorVariation: 0.35, hueVariation: 0.2 }),
    og.CoverModel, { model: model("spruce"), density: 0.017 }));

  // Meadow in the open; litter, moss and seedlings under the trees.
  grow("meadow", { layers: MEADOW | FLOOR | MOSS, waterDepthMax: -0.04, waterDepthFade: 0.08 });
  // Long bent grass on the lip of the bank.
  must(world.insert(grow("bank-grass", { layers: MEADOW | GRAVEL, waterDepthMin: -0.85, waterDepthMax: -0.12, waterDepthFade: 0.2, patchSize: 5, patchThreshold: 0.36, edge: 2 }), og.CoverBlades, {
    density: 330, height: 0.72, heightVariation: 0.55, width: 0.009, curve: 0.85, lean: 0.4, clumpSize: 0.62, clumpLean: 0.75, tufts: 0.62, dryness: 0.28,
    baseColor: { r: 0.035, g: 0.062, b: 0.018 }, tipColor: { r: 0.2, g: 0.27, b: 0.075 },
  }));
  must(world.insert(grow("reeds", { layers: MEADOW | GRAVEL | FLOOR, waterDepthMin: -0.1, waterDepthMax: 0.32, waterDepthFade: 0.1, patchSize: 11, patchThreshold: 0.6, minScale: 0.6, maxScale: 1.1, tilt: 5 }), og.CoverModel, { model: model("reed"), density: 6 }));

  const herbs = (desc: Parameters<typeof og.procgen.herbCards>[0]) => {
    const image = must(og.procgen.herbCards(desc));
    return must(og.load.imagePixels(world, `herbs-${desc?.seed}`, image)).texture;
  };
  // Butterbur in the wet by the water, wood sorrel under the spruces.
  must(world.insert(grow("butterbur", { layers: MEADOW | GRAVEL | FLOOR, waterDepthMin: -1.1, waterDepthMax: -0.14, waterDepthFade: 0.2, patchSize: 9, patchThreshold: 0.57, slopeMax: 34 }), og.CoverBlades, {
    texture: herbs({ seed: 3, variants: 6, leaves: 11, leafLength: 0.5, leafWidth: 0.92, droop: 0.65 }), variants: 6, crossed: true,
    density: 17, height: 0.46, heightVariation: 0.4, width: 0.5, curve: 0.2, lean: 0.12, clumpLean: 0.12, dryness: 0.08,
    baseColor: { r: 0.028, g: 0.055, b: 0.014 }, tipColor: { r: 0.105, g: 0.185, b: 0.045 },
  }));
  must(world.insert(grow("sorrel", { layers: FLOOR | MOSS, shadeMin: 0.3, shadeFade: 0.2, moistureMin: 0.62, patchSize: 6, patchThreshold: 0.45, waterDepthMax: -0.3 }), og.CoverBlades, {
    texture: herbs({ seed: 9, variants: 6, leaves: 18, leafLength: 0.4, leafWidth: 0.8, droop: 0.5 }), variants: 6, crossed: true,
    density: 34, height: 0.15, heightVariation: 0.4, width: 0.2, curve: 0.2, lean: 0.12, clumpLean: 0.1, dryness: 0,
    baseColor: { r: 0.03, g: 0.06, b: 0.014 }, tipColor: { r: 0.1, g: 0.18, b: 0.04 },
  }));
  must(world.insert(grow("ferns", { layers: FLOOR | MOSS, shadeMin: 0.28, shadeFade: 0.25, moistureMin: 0.55, waterDepthMax: -0.35, patchSize: 12, patchThreshold: 0.46, minScale: 0.6, maxScale: 1.35, scaleSkew: 0.5, slopeMax: 38, align: 0.3 }),
    og.CoverModel, { model: model("fern"), density: 0.75 }));
  must(world.insert(grow("daisies", { layers: MEADOW, shadeMax: 0.3, waterDepthMax: -0.3, patchSize: 10, patchThreshold: 0.56, minScale: 0.8, maxScale: 1.4, tilt: 9 }),
    og.CoverModel, { model: model("daisy"), density: 5 }));
}

// The walker is whoever carries the first-person camera; the river's voice is moved to where the water near them breaks.
const RiverVoice = defineComponent("RiverVoice", { loudest: f32(1.6) });

function sounds(world: World) {
  const rush = must(og.audio.createLiveSynth(world, { glide: 0.6, layers: [
    { source: "noise", filter: "lowpass", cutoff: 420, volume: 0.5, lfo: "random", lfoRate: 0.35, lfoCutoff: 0.25, lfoGain: 0.2 },
    { source: "noise", filter: "bandpass", cutoff: 1500, resonance: 0.6, volume: 0.2, lfo: "random", lfoRate: 0.9, lfoCutoff: 0.35, lfoGain: 0.3 },
    { source: "bubbles", frequency: 620, rate: 70, spread: 1.3, rise: 0.12, volume: 0.22 },
  ] }));
  const river = must(world.spawn({ name: "river-voice", position: ORIGIN }));
  must(world.insert(river, og.AudioSource, { sound: rush, spatial: true, refDistance: 7, maxDistance: 160, volume: 0 }));
  must(world.insert(river, RiverVoice, {}));
  const air = must(og.audio.createLiveSynth(world, { layers: [
    { source: "noise", filter: "bandpass", cutoff: 520, resonance: 0.7, volume: 0.13, lfo: "random", lfoRate: 0.16, lfoCutoff: 0.7, lfoGain: 0.75 },
    { source: "noise", filter: "highpass", cutoff: 3800, volume: 0.02, lfo: "random", lfoRate: 0.23, lfoGain: 0.85 },
  ] }));
  const wind = must(world.spawn({ name: "wind-voice", position: ORIGIN }));
  must(world.insert(wind, og.AudioSource, { sound: air, volume: 0.55 }));
}

const Listen = defineSystem("Listen", {
  queries: { voice: { all: [RiverVoice] }, walker: { all: [og.FirstPersonCamera] } },
  access: { read: [RiverVoice, og.FirstPersonCamera, og.Transform, og.AudioSource, og.Water, og.TerrainWater, og.River, og.Lake, og.Sea], write: [og.Transform, og.AudioSource], resources: [og.Wind, og.Weather] },
}, (q, time, world) => {
  if (time.tick % 10 !== 0) return;
  let at = null as Vector3 | null, voice = null as Entity | null;
  for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) {
    if (a.has(og.FirstPersonCamera)) at = { ...must(world.get(a.entity(i), og.Transform)).position };
    else voice = a.entity(i);
  }
  if (!at || !voice) return;
  const { loudest } = must(world.get(voice, RiverVoice));
  const breaking = og.physics.breakingWater(world, at, 70);
  if (!breaking.ok || !breaking.value) { must(world.set(voice, og.AudioSource, { volume: 0 })); return; }
  must(world.set(voice, og.AudioSource, { volume: Math.min(loudest, 0.35 + Math.sqrt(breaking.value.power) / 90) }));
  must(world.set(voice, og.Transform, { position: breaking.value.point }));
});

const Walk = defineSystem("Walk", {
  reads: [og.FirstPersonCamera, og.Input], writes: [og.CharacterController],
}, (q, _time, world) => {
  for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) {
    const hero = a.entity(i), way = og.rig.move(world, hero, VIEW);
    const speed = og.input.isActionDown(world, "hurry") ? WALK * 2.1 : WALK;
    must(world.set(hero, og.CharacterController, { move: { x: way.x * speed, y: 0, z: way.z * speed } }));
  }
});

function stand(world: World, hero: Entity, [x, z, heading, tilt, fov]: (typeof VIEWS)[string]) {
  const info = must(og.terrain.load(world, "base/terrain/valley"));
  const ground = must(og.terrain.sample(world, { data: info.data, x, z }));
  must(world.set(hero, og.Transform, { position: { x, y: ground.height + HALF + 0.02, z } }));
  must(world.set(hero, og.FirstPersonCamera, { yaw: heading * Math.PI / 180, pitch: tilt * Math.PI / 180 }));
  must(world.resource(og.Camera)).fov = fov;
}

function walker(world: World) {
  const hero = must(world.spawn({ name: "hero", position: ORIGIN }));
  must(world.insert(hero, og.Collider, { shape: "capsule", radius: 0.3, height: HALF * 2 - 0.6 }));
  must(world.insert(hero, og.CharacterController, { maxSlope: 44, stepHeight: 0.4, snapDistance: 0.35 }));
  must(world.insert(hero, og.CoverPusher, { radius: 0.4, strength: 0.6 }));
  must(og.rig.defineInput(world, VIEW));
  must(og.input.defineAction(world, { name: "hurry", bindings: [{ control: "ShiftLeft" }] }));
  must(og.rig.attach(world, hero, { view: VIEW, eyeHeight: EYE - HALF, fov: 58 }));
  Object.assign(must(world.resource(og.Camera)), { near: 0.08, far: 9000 });
  must(world.resource(og.PointerLock)).wanted = true;

  // Held on the valley's own ground.
  const edge = VALLEY / 2 - 45;
  Object.assign(must(world.resource(og.WorldBounds)), { min: { x: -edge, y: -100, z: -edge }, max: { x: edge, y: 2000, z: edge } });
  must(world.insert(hero, og.EdgeRule, { action: "hold", radius: 0.5 }));

  const motes = must(world.spawn({ name: "motes", position: { x: 0, y: 1.2, z: 0 } }));
  must(world.insert(motes, og.Parent, { entity: hero }));
  must(world.insert(motes, og.ParticleSystem, { emitter: must(og.load.emitter(world, "base/fx/motes")), seed: 4 }));
  stand(world, hero, VIEWS.river!);
}

export default og.game({
  systems: [...og.systems.rig, Walk, Listen],
  go: { entity: "hero", move: "rig.move" },
  commands: {
    spot(world, args) {
      const place = VIEWS[args[0] ?? ""] ?? (args.length >= 4 ? args.map(Number) as unknown as (typeof VIEWS)[string] : null);
      if (!place) throw new Error(`spot: one of ${Object.keys(VIEWS).join(", ")}, or x:z:heading:tilt:fov`);
      for (const a of must(world.query({ with: [og.FirstPersonCamera] })).archetypes()) stand(world, a.entity(0), place);
    },
  },
  commandHelp: { spot: { usage: "<name> | <x>:<z>:<heading>:<tilt>:<fov>", doc: "Stand the walker at a view of the valley." } },
  start(world) {
    light(world);
    const ground = land(world);
    stones(world, ground.data);
    plants(world, ground);
    sounds(world);
    walker(world);
  },
});
