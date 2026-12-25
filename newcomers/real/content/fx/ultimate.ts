import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
type V3 = [number, number, number];

// Eruption: fire and rubble are dragged out of the ground into one burning ball, it is crushed to a
// point, and then the ground breaks open in fire and rock some 12 m high. The origin is on the ground, the reach about 9 m round it.
const CRACKS = { kind: "cracks", count: 11, branches: 3, length: [3, 8], width: 0.42, spread: 360, jag: 0.75, seed: 6 } as const;
const SPIRES = { kind: "spikes", count: 17, spread: 360, height: [0.8, 4.4], radius: [1.3, 3.8], width: [0.7, 1.7], lean: [8, 46], broken: 0.65, jag: 0.9, seed: 12 } as const;
const ROCK = { map: ref("base/textures/rock"), normal: ref("base/textures/rock_normal"), arm: ref("base/textures/rock_arm"), metalness: 0, color: [1.5, 1.4, 1.3] as V3, tile: [2, 1] as [number, number] };
const LAVA = [[0, [0, 0, 0, 0]], [0.3, [0.5, 0.03, 0, 0.6]], [0.55, [2, 0.2, 0.01, 1]], [1, [5, 1.3, 0.12, 1]]] as [number, [number, number, number, number]][];
const FIRE = [[0, [0, 0, 0, 0]], [0.15, [0.3, 0.05, 0.002, 0.5]], [0.4, [3.4, 0.85, 0.05, 1]], [0.75, [11, 2.9, 0.22, 1]], [1, [20, 7, 1, 1]]] as [number, [number, number, number, number]][];
const BLAST = { columns: 6, rows: 6, mode: { kind: "life" }, blend: true } as const;
const PUFF = { columns: 6, rows: 6, mode: { kind: "life" }, blend: true } as const;

type Range = [number, number];
type Key4 = [number, [number, number, number, number]];

// A share of the fireball. One sheet holds the soot the scene lights and the fire in its gaps
// (base/shaders/fireball); each frame of it is filled by the ball, so its growth is sizeOverLife's.
const fireball = (at: number, sheet: "blast" | "blast2", offset: V3, count: number, angleDegrees: number, radius: number, speed: Range, size: Range, lifetime: Range, heat: number, cool: number) => ({
  at: ["burst", at] as [string, number], life: 0.05, offset, node: { kind: "emitter" as const, asset: {
    look: { kind: "medium" as const }, rate: 0, looping: false, bursts: [{ time: 0, count }], maxParticles: count, shape: { kind: "cone" as const, angleDegrees, radius }, speed, drag: 3, gravity: [0, 1.1, 0] as V3,
    lifetime, size, sizeOverLife: [[0, 0.35], [0.05, 0.72], [0.2, 0.95], [0.5, 1.12], [1, 1.35]] as [number, number][], rotation: [-30, 30] as Range, angularVelocity: [-10, 10] as Range,
    sheet: BLAST, colorOverLife: [[0, [1, 1, 1, 1]], [0.6, [1, 1, 1, 0.95]], [1, [1, 1, 1, 0]]] as Key4[],
    effect: { main: { texture: ref(sheet === "blast" ? "base/textures/blast" : "base/textures/blast2") }, shader: ref("base/shaders/fireball"), params: { heat: [heat], cool: [cool] } },
  } },
});

const CORE: V3 = [0, 3.4, 0];

// Fire that hangs and churns in one place: the ball the spell gathers.
const ember = (at: [string, number], life: number, rate: number, size: Range, sizeOverLife: [number, number][], lifetime: Range, radius: number) => ({
  at, life, offset: CORE, node: { kind: "emitter" as const, asset: {
    look: { kind: "medium" as const }, rate, maxParticles: 12, shape: { kind: "sphere" as const, radius }, speed: [0, 0.4] as Range, gravity: [0, 0, 0] as V3, lifetime, size, sizeOverLife,
    rotation: [0, 360] as Range, angularVelocity: [-140, 140] as Range, sheet: { ...BLAST, mode: { kind: "life" as const, cycles: 0.4 } }, colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [0.8, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]] as Key4[],
    effect: { main: { texture: ref("base/textures/blast") }, shader: ref("base/shaders/fireball"), params: { heat: [1.3], cool: [2.5] } },
  } },
});

export default file.vfx({
  duration: 5.6,
  events: [{ time: 0, name: "gather" }, { time: 1.6, name: "hold" }, { time: 1.85, name: "burst" }, { time: 3.5, name: "fade" }],
  elements: [
    // Gather: heat runs in along the cracks, fire and stones are dragged off the ground into one
    // ball that swells and splits, and the light goes out of everything else.
    { at: "gather", until: "burst", offset: [0, 0.03, 0], node: { kind: "mesh", shape: CRACKS, scale: curve([0, 0.1], [0.35, 0.7], [0.86, 0.95], [1, 0.95]),
      effect: { look: { kind: "emissive", opacity: 0.6 }, doubleSided: true, main: { texture: ref("base/textures/lava"), channel: "red", uv: { tile: [4, 1], scroll: [1.1, 0] } }, ramp: LAVA, intensity: curve([0, 0], [0.3, 0.6], [0.84, 1.6], [0.9, 0.5], [1, 0.3]) } } },
    { at: "gather", until: "hold", offset: CORE, node: { kind: "light", color: [1, 0.36, 0.08], distance: 16, intensity: curve([0, 0], [0.4, 14], [0.7, 45], [0.76, 30], [0.88, 80], [1, 120]) } },
    { at: "gather", until: "hold", offset: CORE, node: { kind: "screen", brightness: curve([0, 0], [1, -0.05]), saturation: curve([0, 0], [1, -0.12]), vignette: curve([0, 0], [1, 0.6]) } },
    { at: "gather", life: 1.35, offset: [0, 0.3, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 85, maxParticles: 90, shape: { kind: "ring", inner: 7, radius: 10 }, speed: [-9, -4], gravity: [0, 0.4, 0], drag: 0.3,
      lifetime: [0.6, 1], size: [1.3, 3.4], rotation: [0, 360], angularVelocity: [-30, 30], texture: ref("base/textures/dust_smoke"), sheet: PUFF, color: [0.42, 0.37, 0.32, 0.36],
      colorOverLife: [[0, [1, 1, 1, 0]], [0.35, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]] } } },
    // Long threads of fire, off the ground all round and up into it.
    { at: ["gather", 0.1], until: ["hold", -0.42], offset: [0, 0.1, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 90, rateOverTime: [[0, 0.25], [1, 1.8]], duration: 1.08, maxParticles: 110, shape: { kind: "ring", inner: 4.5, radius: 8.5 }, spread: 25, speed: [-5, -2], drag: 1.1, gravity: [0, 0.6, 0],
      attractors: [{ position: [0, 3.1, 0], strength: 88, swirl: 34, radius: 14 }], lifetime: [0.5, 0.72], size: [0.05, 0.16], sizeOverLife: [[0, 0.2], [0.5, 1], [1, 0.5]], trail: { lifetime: 0.24, width: 1 },
      color: [5.5, 1.1, 0.05, 1], colorOverLife: [[0, [0.3, 0.2, 0.2, 0]], [0.25, [0.6, 0.5, 0.4, 1]], [0.85, [1.6, 2, 2.5, 1]], [1, [1.6, 2, 2.5, 0]]] } } },
    { at: ["gather", 0.2], until: ["hold", -0.42], offset: [0, 0.2, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive", opacity: 0.25 }, rate: 48, rateOverTime: [[0, 0.25], [1, 1.8]], duration: 0.98, maxParticles: 50, shape: { kind: "ring", inner: 2.5, radius: 5.5 }, spread: 25, speed: [-4, -1], drag: 1.3, gravity: [0, 1, 0],
      attractors: [{ position: [0, 3, 0], strength: 70, swirl: 30, radius: 12 }], lifetime: [0.4, 0.66], size: [0.8, 1.7], align: { kind: "velocity", stretch: 0.22 }, sizeOverLife: [[0, 0.4], [0.4, 1], [1, 0.45]],
      colorOverLife: [[0, [0, 0, 0, 0]], [0.25, [0.45, 0.4, 0.35, 1]], [0.8, [0.7, 0.7, 0.7, 1]], [1, [0, 0, 0, 0]]], effect: { main: { texture: ref("base/textures/jet"), channel: "red" }, ramp: FIRE } } } },
    { at: "gather", life: 0.95, offset: [0, 0.1, 0], node: { kind: "emitter", asset: {
      render: { kind: "mesh", mesh: ref("base/models/stone") }, look: { kind: "surface" }, rate: 60, rateOverTime: [[0, 0.5], [1, 1.5]], duration: 0.95, maxParticles: 90, shape: { kind: "ring", inner: 1, radius: 6 }, speed: [-1, 0], gravity: [0, 1, 0], drag: 1.2,
      attractors: [{ position: [0, 3.1, 0], strength: 42, swirl: 16, radius: 12 }], lifetime: [0.6, 0.85], size: [0.08, 0.5], sizeOverLife: [[0, 0], [0.1, 1], [0.92, 1], [1, 0]], rotation: [0, 360], angularVelocity: [-260, 260],
      color: [0.2, 0.18, 0.16, 1], colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 1, 1, 1]]] } } },
    // The ball: fire over fire, each lot larger than the last, then all of it crushed.
    ember(["gather", 0.35], 0.4, 9, [1.2, 2], [[0, 0.3], [0.5, 1], [1, 1.25]], [0.35, 0.55], 0.1),
    ember(["gather", 0.7], 0.45, 11, [2.6, 3.8], [[0, 0.45], [0.5, 1], [1, 1.2]], [0.35, 0.55], 0.25),
    ember(["gather", 1.1], 0.4, 14, [4.4, 6], [[0, 0.5], [0.5, 1], [1, 1.1]], [0.3, 0.5], 0.4),
    ember(["hold", -0.04], 0.03, 200, [4.6, 6], [[0, 1], [0.35, 0.45], [0.8, 0.2], [1, 0]], [0.2, 0.25], 0.12),
    { at: ["gather", 0.35], until: "hold", offset: CORE, node: { kind: "glow", color: [0.34, 0.085, 0.01, 1], size: curve([0, 0], [0.5, 6], [1, 13]) } },
    { at: ["gather", 0.85], until: "burst", node: { kind: "shaft", color: [0.42, 0.1, 0.008, 1], height: 18, radius: [1.5, 0.8], rise: 12, streaks: 0.5, brightness: curve([0, 0], [0.7, 0.8], [0.76, 1.3], [0.85, 0.1], [1, 0]) } },
    { at: ["gather", 0.3], node: { kind: "shake", trauma: 0.2 } },
    { at: ["gather", 0.8], node: { kind: "shake", trauma: 0.32 } },
    { at: ["gather", 1.25], node: { kind: "shake", trauma: 0.45 } },
    { at: "gather", until: "burst", node: { kind: "wind", strength: curve([0, 0], [0.8, -9], [1, -3]), radius: 10 } },
    // Hold: it is crushed to one white point. Everything stops, the picture goes dark round it.
    { at: "hold", life: 0.25, node: { kind: "hit-stop" } },
    { at: "hold", until: "burst", offset: CORE, node: { kind: "screen", brightness: curve([0, -0.05], [0.25, -0.1], [1, -0.12]), saturation: curve([0, -0.12], [0.25, -0.4], [1, -0.5]), vignette: 0.75 } },
    { at: "hold", until: "burst", offset: CORE, node: { kind: "mesh", faceCamera: true, shape: { kind: "quad" }, size: [7, 7, 1], scale: curve([0, 1.4], [0.3, 0.75], [0.85, 0.5], [1, 0.15]), effect: { look: { kind: "emissive" }, color: [10, 4, 0.8, 1], main: { texture: ref("base/textures/star"), channel: "red" } } } },
    { at: "hold", until: "burst", offset: CORE, node: { kind: "light", color: [1, 0.5, 0.15], distance: 10, intensity: curve([0, 90], [0.3, 16], [1, 6]) } },
    // Burst. The first instant is the shape of the blow: spears of light out of the ground, black rock before them.
    { at: "burst", life: 0.17, offset: [0, 0.5, 0], node: { kind: "mesh", faceCamera: true, shape: { kind: "rays", count: 30, length: [3.5, 15], width: 0.55, inner: 0.3, seed: 5 }, scale: curve([0, 0.55], [0.2, 1], [1, 1.3]),
      effect: { look: { kind: "emissive" }, color: [10, 3.6, 0.5, 1], alpha: curve([0, 1], [0.25, 0.7], [0.55, 0.16], [0.8, 0.03], [1, 0]) } } },
    { at: "burst", life: 0.18, offset: [0, 1.2, 0], node: { kind: "mesh", faceCamera: true, shape: { kind: "quad" }, size: [15, 15, 1], scale: curve([0, 0.6], [0.2, 1.05], [1, 1.2]), effect: { look: { kind: "emissive" }, color: [9, 4.4, 1, 1], main: { texture: ref("base/textures/star"), channel: "red" }, alpha: curve([0, 1], [0.4, 0.6], [1, 0]) } } },
    { at: "burst", life: 0.2, offset: [0, 1.5, 0], node: { kind: "screen", blur: curve([0, 0], [0.2, 0.1], [1, 0]), aberration: curve([0, 5], [1, 0]), lens: curve([0, 0.12], [1, 0]) } },
    { at: "burst", node: { kind: "shake", trauma: 1 } },
    { at: ["burst", 0.06], life: 0.6, node: { kind: "slow-motion", pace: curve([0, 0.25], [0.5, 0.3], [1, 1]) } },
    { at: "burst", life: 1.8, offset: [0, 2.6, 0], node: { kind: "light", color: [1, 0.42, 0.12], distance: 28, intensity: curve([0, 420], [0.06, 200], [0.25, 80], [0.6, 22], [1, 0]) } },
    // Tongues of fire thrown up and out, faster than the ball behind them.
    { at: "burst", life: 0.06, offset: [0, 0.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive", opacity: 0.35 }, rate: 0, looping: false, bursts: [{ time: 0, count: 20 }], maxParticles: 20, shape: { kind: "cone", angleDegrees: 68, radius: 0.9 }, speed: [16, 42], drag: 4.2, gravity: [0, -2, 0],
      lifetime: [0.25, 0.6], size: [1.1, 2.6], align: { kind: "velocity", stretch: 0.17 }, sizeOverLife: [[0, 0.5], [0.3, 1], [1, 0.7]], colorOverLife: [[0, [1.4, 1.5, 1.8, 1]], [0.35, [0.9, 0.8, 0.7, 1]], [1, [0, 0, 0, 0]]],
      effect: { main: { texture: ref("base/textures/jet"), channel: "red" }, ramp: FIRE } } } },
    fireball(0, "blast", [0, 2.3, 0], 9, 50, 1.1, [6, 19], [5.5, 8.5], [1.9, 2.8], 1.25, 0.62),
    fireball(0.05, "blast2", [0, 0.6, 0], 8, 20, 0.7, [16, 42], [4.2, 7], [2, 3], 1, 0.5),
    // Burning rocks: they draw long arcs of fire and soot over the sky.
    { at: "burst", life: 0.05, offset: [0, 0.8, 0], node: { kind: "emitter", seed: 77, asset: {
      render: { kind: "mesh", mesh: ref("base/models/stone") }, look: { kind: "surface" }, rate: 0, looping: false, bursts: [{ time: 0, count: 11 }], maxParticles: 11, shape: { kind: "cone", angleDegrees: 64, radius: 0.8 }, speed: [15, 25], drag: 0.25, gravity: [0, -11, 0],
      lifetime: [1.4, 2.4], size: [0.3, 0.65], rotation: [0, 360], angularVelocity: [-400, 400], color: [0.1, 0.08, 0.07, 1], colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 1, 1, 1]]], subEmitters: [{ emitter: ref("base/fx/chunk_trail"), trigger: "life", inheritVelocity: 0.12 }] } } },
    // The same seed and flight: a line of fire behind each of them.
    { at: "burst", life: 0.05, offset: [0, 0.8, 0], node: { kind: "emitter", seed: 77, asset: {
      look: { kind: "emissive" }, rate: 0, looping: false, bursts: [{ time: 0, count: 11 }], maxParticles: 11, shape: { kind: "cone", angleDegrees: 64, radius: 0.8 }, speed: [15, 25], drag: 0.25, gravity: [0, -11, 0],
      lifetime: [1.4, 2.4], size: [0.7, 1.3], trail: { lifetime: 0.42, width: 0.5, head: false }, color: [4.5, 0.95, 0.04, 1], colorOverLife: [[0, [1.6, 2, 2, 1]], [0.4, [1, 0.9, 0.7, 1]], [1, [0.25, 0.08, 0.02, 0]]] } } },
    { at: "burst", until: "fade", node: { kind: "solid", shape: SPIRES, scale: curve([0, 0.5], [0.035, 1.12], [0.08, 0.98], [0.12, 1], [1, 1]), surface: ROCK } },
    { at: "fade", life: 1.9, acceleration: [0, -2.6, 0], node: { kind: "solid", shape: SPIRES, surface: ROCK, fade: 0.5 } },
    { at: "burst", life: 2.4, node: { kind: "mesh", shape: SPIRES, scale: curve([0, 0.505], [0.024, 1.13], [0.055, 0.99], [0.083, 1.01], [1, 1.01]),
      effect: { look: { kind: "emissive" }, main: { texture: ref("base/textures/veins"), channel: "red" }, ramp: LAVA, intensity: curve([0, 3], [0.15, 1.8], [0.5, 0.8], [1, 0]) } } },
    { at: "burst", life: 3.6, offset: [0, 0.03, 0], node: { kind: "mesh", shape: CRACKS, scale: curve([0, 0.82], [0.03, 1.1], [1, 1.1]),
      effect: { look: { kind: "emissive", opacity: 0.6 }, doubleSided: true, main: { texture: ref("base/textures/lava"), channel: "red", uv: { tile: [4, 1], scroll: [0.12, 0] } }, ramp: LAVA, intensity: curve([0, 3], [0.15, 1.6], [0.5, 0.7], [1, 0]), erosion: curve([0, 0], [0.4, 0.15], [1, 0.9]), erosionSoftness: 0.3, noise: { uv: { tile: [6, 1] } } } } },
    { at: "burst", life: 3.6, node: { kind: "decal", size: [15, 1, 15], texture: ref("base/textures/scorch"), roughness: 0.95, fade: 1.3 } },
    // The front it drives out: bent air, then dust along the ground.
    { at: "burst", life: 0.45, offset: [0, 0.4, 0], node: { kind: "mesh", shape: { kind: "sphere" }, scale: curve([0, 2], [1, 26]), effect: { look: { kind: "distortion", strength: 0.07 }, doubleSided: true, fresnel: { power: 3 }, alpha: curve([0, 1], [1, 0]) } } },
    { at: "burst", life: 0.12, offset: [0, 0.35, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 0, looping: false, bursts: [{ time: 0, count: 60 }], maxParticles: 60, shape: { kind: "ring", radius: 0.8 }, spread: 14, speed: [6, 34], drag: 2.7, gravity: [0, 0.25, 0],
      lifetime: [1.3, 2.8], size: [2.2, 5], sizeOverLife: [[0, 0.4], [0.2, 1], [1, 1.9]], rotation: [0, 360], angularVelocity: [-14, 14],
      texture: ref("base/textures/dust_smoke"), sheet: PUFF, color: [0.4, 0.35, 0.3, 0.6], colorOverLife: [[0, [1, 1, 1, 0]], [0.05, [1, 1, 1, 1]], [0.4, [1, 1, 1, 0.7]], [1, [1, 1, 1, 0]]] } } },
    { at: "burst", life: 0.75, offset: [0, 0.12, 0], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "quad" }, look: { kind: "medium" }, scale: { kind: "curve", keys: [[0, 2], [0.12, 11], [0.4, 21], [1, 29]] },
      effect: { look: { kind: "medium" }, doubleSided: true, color: [0.6, 0.52, 0.44, 1], main: { texture: ref("base/textures/dustring"), channel: "red" }, alpha: curve([0, 0.9], [0.4, 0.6], [1, 0]) } } },
    { at: "burst", life: 3.6, offset: [0, 0.4, 0], node: { kind: "debris", count: 90, shape: { kind: "model", asset: ref("base/models/stone") }, size: [0.06, 0.42], speed: [6, 19], spread: 58, radius: 1.4, spin: 900, surface: ROCK, fade: 0.8 } },
    { at: "burst", life: 0.08, offset: [0, 0.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 0, looping: false, bursts: [{ time: 0, count: 260 }], maxParticles: 260, shape: { kind: "cone", angleDegrees: 72, radius: 0.8 }, speed: [6, 34], drag: 1.7, gravity: [0, -9.8, 0], lifetime: [0.5, 2.2], size: [0.02, 0.07],
      align: { kind: "velocity", stretch: 0.035 }, collision: { against: "depth", bounce: 0.35 }, color: [14, 4.4, 0.7, 1], colorOverLife: [[0, [1, 1.2, 1.5, 1]], [0.4, [0.9, 0.7, 0.6, 1]], [1, [0.2, 0.05, 0.03, 0]]] } } },
    // Fade: a dark column leans away, embers sink through it.
    { at: ["burst", 0.5], life: 2, offset: [0, 1, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 8, maxParticles: 24, shape: { kind: "cone", angleDegrees: 22, radius: 1.2 }, speed: [1.5, 3.5], drag: 0.6, gravity: [0.25, 0.4, 0], lifetime: [2, 3.4], size: [2.6, 4.6], sizeOverLife: [[0, 0.5], [1, 1.7]], rotation: [0, 360], angularVelocity: [-10, 10],
      texture: ref("base/textures/dust_smoke"), sheet: PUFF, color: [0.12, 0.11, 0.1, 0.85], colorOverLife: [[0, [1, 1, 1, 0]], [0.25, [1, 1, 1, 1]], [0.6, [1, 1, 1, 0.6]], [1, [1, 1, 1, 0]]] } } },
    { at: ["burst", 0.5], life: 2, offset: [0, 3, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 60, maxParticles: 180, shape: { kind: "box", halfExtents: [5, 2.5, 5] }, speed: [0, 0.4], gravity: [0, -0.5, 0], drag: 0.6, field: { kind: "curl", strength: 3, frequency: 0.4 }, lifetime: [1.2, 3], size: [0.015, 0.05], color: [8, 1.9, 0.25, 1],
      colorOverLife: [[0, [1, 1, 1, 0]], [0.1, [1, 1, 1, 1]], [0.7, [0.6, 0.4, 0.4, 1]], [1, [0, 0, 0, 0]]] } } },
  ],
});
