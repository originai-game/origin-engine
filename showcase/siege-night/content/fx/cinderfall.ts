import { file, ref } from "@origingame/engine/author";

// Cinderfall, the knight's ultimate. At his feet, +Z the way he faces; the
// ground breaks AHEAD metres in front of him. Four beats, each written
// against its event: he gathers (0 to strike), the world holds on the cut
// (strike to burst), the ground erupts (burst), and it cools.
const STRIKE = 1.1;
const BURST = 1.25;
const AHEAD = 4;

const flames = ref("base/vfx/cinematic-realism/textures/flames");
const dust = ref("base/vfx/cinematic-realism/textures/dust");
const spark = ref("base/textures/spark");
const noise = ref("base/textures/noise");
const stone = { map: ref("base/textures/castle-stone-diff"), normal: ref("base/textures/castle-stone-nor"), color: [0.3, 0.26, 0.24], roughness: 0.92, tile: [2.5, 1] } as const;

const flameSheet = { columns: 8, rows: 4, frames: 32, blend: false, mode: { kind: "random" } } as const;
const smokeSheet = { columns: 16, rows: 4, frames: 64, blend: true, mode: { kind: "life", cycles: 1 } } as const;
const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

/** Molten rock over a shape: how far along it the heat has run, and how hot it is, over the element's life. */
const molten = (run: ReturnType<typeof curve> | number, heat: ReturnType<typeof curve> | number, params: Record<string, number[]> = {}) =>
  ({ look: { kind: "emissive", opacity: 0.6 }, shader: ref("base/fx/molten"), custom: [run, heat], params, doubleSided: true, softDepth: 0 }) as const;

/** Rock that breaks out of the ground, its heat over it, cooling as it stands. */
const STAND = 3.2;
function spires(late: number, z: number, shape: { count: number; radius: [number, number]; height: [number, number]; width: [number, number]; lean: [number, number]; seed: number }) {
  const body = { kind: "spikes", spread: 360, jag: 0.85, ...shape } as const;
  const scale = curve([0, 0.04], [0.012, 0.7], [0.024, 1.07], [0.045, 1], [0.78, 1], [1, 0.8]);
  const place = { at: ["burst", late] as const, offset: [0, 0, z] as const };
  return [
    { ...place, life: STAND, node: { kind: "solid", shape: body, surface: stone, scale, fade: 0.7 } },
    { ...place, life: STAND - 0.5, node: { kind: "mesh", shape: body, scale, effect: molten(2, curve([0, 1], [0.05, 0.95], [0.14, 0.62], [0.4, 0.4], [1, 0]), { root: [0.8], body: [0.22], grain: [1.3] }) } },
  ] as const;
}

export default file.vfx({
  duration: 7,
  events: [{ name: "strike", time: STRIKE }, { name: "burst", time: BURST }],
  elements: [
    // He gathers: the light goes out of the yard and into him.
    { at: 0, until: "strike", node: { kind: "screen", brightness: curve([0, 0], [0.5, -0.1], [1, -0.2]), saturation: curve([0, 0], [1, -0.3]), contrast: curve([0, 0], [1, 0.12]), vignette: curve([0, 0], [1, 0.75]), blur: curve([0, 0], [0.85, 0], [1, 0.05]) } },
    { at: 0, node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/swell"), volume: 1, pitch: [0.62, 0.66] } },
    { at: 0.05, until: ["burst", 0.4], offset: [0, 0.03, 0], node: { kind: "mesh", shape: { kind: "cracks", count: 8, length: [1, 2.4], width: 0.2, jag: 0.7, branches: 2, seed: 4 }, effect: molten(curve([0, 0], [0.7, 1.02], [1, 1.02]), curve([0, 0.4], [0.7, 0.8], [0.85, 0.6], [1, 0]), { root: [0.45], body: [0.6], seam: [1] }) } },
    ...[0, 1].map((i) => ({
      at: 0.12 + i * 0.22, until: ["strike", -0.06] as const, rotate: [0, i * 165, 0] as const,
      node: {
        kind: "mesh", spin: [0, 420 + i * 130, 0], scale: curve([0, 1.25], [1, 0.72]),
        shape: { kind: "spiral", turns: 1.15 + i * 0.35, radius: [1.5, 0.35], height: [0.08, 1.7 + i * 0.4], width: 0.34, peak: 0.35 },
        effect: {
          look: { kind: "emissive" }, doubleSided: true, intensity: curve([0, 0], [0.3, 1.4], [0.85, 2.2], [1, 0]),
          main: { texture: noise, channel: "red", uv: { tile: [3, 0.6], scroll: [-2.6, 0.2] } },
          ramp: [[0, [0.4, 0.04, 0.01, 0]], [0.42, [1.2, 0.2, 0.03, 0.15]], [0.62, [2.6, 0.8, 0.12, 1]], [1, [5, 3.2, 1.3, 1]]],
          erosion: 0.12, erosionSoftness: 0.4, noise: { texture: noise, channel: "red", uv: { tile: [5, 1], scroll: [-3.4, 0] } },
        },
      },
    }) as const),
    // Embers torn out of the air and wound in.
    { at: 0, life: 0, offset: [0, 1, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, duration: 0.8, looping: false, rate: 190, maxParticles: 200, space: "local",
      shape: { kind: "sphere", radius: 3.4, surface: true }, speed: [0, 0.4], lifetime: [0.4, 0.75], drag: 1.2,
      attractors: [{ position: [0, 0.1, 0], strength: 26, radius: 6, swirl: 13 }],
      align: { kind: "velocity", stretch: 0.07 }, size: [0.012, 0.03],
      colorOverLife: [[0, [1.5, 0.3, 0.04, 0]], [0.3, [2.4, 0.5, 0.05, 1]], [1, [5, 1.8, 0.4, 1]]], texture: spark,
    } } },
    // Grit and chips lifted off the flagstones.
    { at: 0.15, life: 0, offset: [0, 0.05, 0.3], node: { kind: "emitter", asset: {
      look: { kind: "surface", roughness: 0.95 }, render: { kind: "mesh", mesh: "tetrahedron" }, duration: 0.7, looping: false, rate: 60, maxParticles: 50,
      shape: { kind: "cone", angleDegrees: 8, radius: 1.9 }, speed: [0.3, 1.3], gravity: [0, 1.1, 0], drag: 0.6, lifetime: [0.6, 1], rotation: [0, 360], angularVelocity: [-220, 220],
      size: [0.025, 0.085], color: [0.13, 0.115, 0.1, 1],
    } } },
    { at: 0.1, life: 0, offset: [0, 0.1, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, duration: 0.8, looping: false, rate: 20, maxParticles: 24, space: "local",
      shape: { kind: "sphere", radius: 2.2, surface: false }, speed: [0, 0.3], attractors: [{ position: [0, 0, 0], strength: 5, radius: 5, swirl: 9 }],
      lifetime: [0.8, 1.2], rotation: [0, 360], size: [0.7, 1.2], color: [0.32, 0.28, 0.25, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.35, [1, 1, 1, 0.22]], [1, [1, 1, 1, 0]]],
      sheet: smokeSheet, softDistance: 0.5, texture: dust,
    } } },
    { at: 0.2, life: 0, offset: [0, 0.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "distortion", strength: 0.018 }, duration: 0.8, looping: false, rate: 26, maxParticles: 30,
      shape: { kind: "sphere", radius: 0.7, surface: false }, speed: [0.2, 0.6], gravity: [0, 2.4, 0], lifetime: [0.4, 0.7], size: [0.6, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.4, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: 0, until: "strike", offset: [0, 0.35, 0.5], node: { kind: "light", color: [1, 0.3, 0.07], distance: 7, intensity: curve([0, 0], [0.4, 4], [0.88, 12], [1, 3]) } },

    // The cut, and the world holds on it.
    { at: "strike", until: "burst", node: { kind: "hit-stop" } },
    { at: "strike", until: "burst", offset: [0, 1.1, AHEAD], node: { kind: "screen", saturation: -0.92, contrast: 0.5, brightness: -0.16, vignette: 0.9, blur: curve([0, 0], [0.2, 0.2], [1, 0.08]), aberration: 3 } },
    { at: "strike", node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/crack"), volume: 1, pitch: [0.7, 0.75] } },
    { at: ["strike", -0.03], life: 0.24, offset: [0, 1.15, 0], rotate: [0, 80, 7], node: { kind: "mesh", shape: { kind: "spiral", turns: -0.46, radius: [1.5, 2.1], width: 0.3, peak: 0.75, tilt: 80 }, effect: {
      look: { kind: "emissive" }, doubleSided: true, intensity: curve([0, 1.6], [0.6, 1.1], [1, 0]), color: [2.4, 1.5, 0.8, 1],
      erosion: curve([0, 0], [0.5, 0.1], [1, 1]), erosionSoftness: 0.3, noise: { texture: noise, channel: "red", uv: { tile: [2, 0.5], scroll: [1, 0] } },
    } } },
    { at: "strike", life: 0.17, offset: [0, 1.1, AHEAD - 0.6], node: { kind: "mesh", faceCamera: true, shape: { kind: "rays", count: 22, inner: 0.05, length: [0.35, 4.6], width: 0.055, seed: 9 }, scale: curve([0, 0.35], [0.2, 1], [1, 1.12]), effect: { look: { kind: "emissive" }, doubleSided: true, softDepth: 0, color: [4, 3.6, 3, 1], alpha: curve([0, 1], [0.75, 0.9], [1, 0]) } } },
    { at: "strike", life: 0.17, offset: [0, 1.1, AHEAD - 0.6], node: { kind: "glow", color: [3, 2.7, 2.2, 1], size: curve([0, 0.2], [0.2, 0.55], [1, 0.3]) } },
    // One crack runs from the blade to where the ground will break, and stays.
    { at: "strike", life: 5.4, offset: [0, 0.035, 0.7], node: { kind: "mesh", shape: { kind: "cracks", count: 1, spread: 0, length: [6.6, 6.6], width: 0.55, jag: 0.6, branches: 6, seed: 12 }, effect: molten(curve([0, 0], [0.026, 1.02], [1, 1.02]), curve([0, 1], [0.05, 0.9], [0.2, 0.55], [0.6, 0.3], [1, 0]), { root: [0], body: [0.65], seam: [1] }) } },

    // The ground breaks.
    { at: "burst", life: 0.5, offset: [0, 1.6, AHEAD], node: { kind: "screen", color: [1, 0.82, 0.58], flash: curve([0, 0.5], [0.06, 0.32], [0.2, 0]), blur: curve([0, 0.3], [0.12, 0.12], [0.35, 0]), aberration: curve([0, 9], [0.5, 2], [1, 0]), lens: curve([0, 0.16], [0.3, -0.05], [1, 0]), contrast: curve([0, 0.2], [1, 0]) } },
    { at: "burst", node: { kind: "shake", trauma: 0.95 } },
    { at: ["burst", 0.16], node: { kind: "shake", trauma: 0.4 } },
    { at: "burst", node: { kind: "sound", asset: ref("base/fx/cinderfall-blast"), volume: 1, pitch: [0.86, 0.92] } },
    { at: ["burst", 0.03], node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/thud"), volume: 1, pitch: [0.5, 0.55] } },
    { at: "burst", life: 0.12, offset: [0, 0.8, AHEAD], node: { kind: "glow", color: [3, 1.5, 0.5, 1], size: curve([0, 2.5], [0.4, 4.5], [1, 0]) } },
    ...spires(0, AHEAD, { count: 11, radius: [0.35, 1.5], height: [1.3, 5.2], width: [0.45, 1.5], lean: [10, 58], seed: 21 }),
    ...spires(-0.02, AHEAD - 1.9, { count: 5, radius: [0.1, 0.8], height: [0.4, 1.7], width: [0.25, 0.6], lean: [14, 52], seed: 7 }),
    ...spires(0.06, AHEAD + 2, { count: 7, radius: [0.4, 1.7], height: [0.8, 3.2], width: [0.35, 0.9], lean: [12, 50], seed: 33 }),
    { at: "burst", life: 5, offset: [0, 0.03, AHEAD], node: { kind: "mesh", shape: { kind: "cracks", count: 11, length: [2, 4.6], width: 0.6, jag: 0.65, branches: 3, seed: 2 }, effect: molten(curve([0, 0], [0.03, 1.02], [1, 1.02]), curve([0, 1], [0.05, 0.75], [0.18, 0.46], [0.5, 0.26], [1, 0]), { root: [0.35], body: [0.5], seam: [1] }) } },
    // Fire driven up through the rock.
    { at: "burst", life: 0, offset: [0, 0.1, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "emissive", opacity: 0.85 }, duration: 0.5, looping: false, bursts: [{ time: 0, count: 42 }], rate: 110, maxParticles: 100,
      shape: { kind: "cone", angleDegrees: 24, radius: 0.9 }, speed: [6, 19], drag: 3.1, gravity: [0, 2, 0], lifetime: [0.35, 1.05], rotation: [0, 360], angularVelocity: [-120, 120],
      size: [0.7, 1.3], sizeOverLife: [[0, 0.5], [0.3, 1.7], [1, 2.6]],
      colorOverLife: [[0, [4, 1.9, 0.45, 1]], [0.16, [2, 0.55, 0.06, 1]], [0.5, [0.75, 0.1, 0.008, 0.9]], [1, [0.03, 0.006, 0.003, 0]]],
      noise: { frequency: 1.1, scroll: 0.8, strength: 2.2 }, sheet: flameSheet, softDistance: 0.3, texture: flames,
    } } },
    // Soot over the fire, leaning with the wind.
    { at: ["burst", 0.05], life: 0, offset: [0, 0.5, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, duration: 0.7, looping: false, bursts: [{ time: 0, count: 22 }], rate: 26, maxParticles: 42,
      shape: { kind: "cone", angleDegrees: 22, radius: 1.2 }, speed: [1, 6.5], drag: 1.9, gravity: [0.35, 0.45, 0.1], lifetime: [2, 3.6], rotation: [0, 360], angularVelocity: [-22, 22],
      size: [1.6, 2.5], sizeOverLife: [[0, 0.5], [0.3, 1.3], [1, 1.75]], color: [0.1, 0.085, 0.075, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.06, [1, 1, 1, 1]], [0.5, [1.3, 1.3, 1.3, 0.8]], [1, [1.8, 1.8, 1.8, 0]]],
      noise: { frequency: 0.5, scroll: 0.3, strength: 0.7 }, sheet: smokeSheet, softDistance: 0.4, texture: dust, wind: 1,
    } } },
    // Dust pushed out along the ground.
    { at: "burst", life: 0, offset: [0, 0.55, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, duration: 0.06, looping: false, bursts: [{ time: 0, count: 44 }], rate: 0, maxParticles: 44,
      shape: { kind: "cone", angleDegrees: 86, radius: 1.1 }, speed: [9, 18], drag: 3, gravity: [0, 0.25, 0], lifetime: [1, 1.9], rotation: [0, 360], size: [1, 1.8], sizeOverLife: [[0, 0.5], [0.25, 1.4], [1, 1.9]],
      color: [0.42, 0.37, 0.32, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.05, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.7]], [1, [1, 1, 1, 0]]], sheet: smokeSheet, softDistance: 0.25, texture: dust, wind: 1,
    } } },
    { at: "burst", life: 0.34, offset: [0, 0.12, AHEAD], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.72, band: 0.28 } }, scale: curve([0, 0.8], [0.35, 5.4], [1, 9]), effect: {
      look: { kind: "emissive" }, doubleSided: true, intensity: curve([0, 2], [0.4, 1], [1, 0]), color: [2.6, 0.9, 0.2, 1],
      erosion: curve([0, 0.25], [1, 0.95]), erosionSoftness: 0.35, noise: { texture: noise, channel: "red", uv: { tile: [7, 0.5] } },
    } } },
    { at: "burst", life: 0, offset: [0, 1.2, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "distortion", strength: 0.07 }, duration: 0.05, looping: false, bursts: [{ time: 0, count: 1 }], rate: 0, maxParticles: 1, lifetime: [0.32, 0.32], speed: [0, 0], size: [1.5, 1.5], sizeOverLife: [[0, 1], [1, 11]], colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    // Slabs, chips and sparks.
    { at: "burst", life: 0, offset: [0, 0.4, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "surface", roughness: 0.92 }, render: { kind: "mesh", mesh: "box" }, duration: 0.05, looping: false, bursts: [{ time: 0, count: 20 }], rate: 0, maxParticles: 20,
      shape: { kind: "cone", angleDegrees: 42, radius: 1.2 }, speed: [6, 13], gravity: [0, -13, 0], drag: 0.1, lifetime: [2.2, 3.4], rotation: [0, 360], angularVelocity: [-420, 420],
      size: [0.16, 0.42], heightOverLife: [[0, 0.35], [1, 0.35]], sizeOverLife: [[0, 1], [0.85, 1], [1, 0]], color: [0.075, 0.066, 0.06, 1], collision: { against: "depth", bounce: 0.28, friction: 0.6 },
    } } },
    { at: "burst", life: 0, offset: [0, 0.3, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "surface", roughness: 0.95 }, render: { kind: "mesh", mesh: "tetrahedron" }, duration: 0.05, looping: false, bursts: [{ time: 0, count: 90 }], rate: 0, maxParticles: 90,
      shape: { kind: "cone", angleDegrees: 58, radius: 1.3 }, speed: [5, 17], gravity: [0, -13, 0], drag: 0.3, lifetime: [1.4, 2.8], rotation: [0, 360], angularVelocity: [-600, 600],
      size: [0.04, 0.15], sizeOverLife: [[0, 1], [0.85, 1], [1, 0]], color: [0.06, 0.053, 0.048, 1], collision: { against: "depth", bounce: 0.3, friction: 0.6 },
    } } },
    { at: "burst", life: 0, offset: [0, 0.3, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, duration: 0.05, looping: false, bursts: [{ time: 0, count: 150 }], rate: 0, maxParticles: 150,
      shape: { kind: "cone", angleDegrees: 62, radius: 0.8 }, speed: [8, 26], gravity: [0, -9.8, 0], drag: 1.3, lifetime: [0.35, 1.2], align: { kind: "velocity", stretch: 0.045 }, size: [0.03, 0.065],
      colorOverLife: [[0, [7, 3.4, 0.9, 1]], [0.4, [4, 0.9, 0.1, 1]], [1, [1.4, 0.2, 0.02, 0]]], texture: spark, collision: { against: "depth", bounce: 0.35, friction: 0.4 },
    } } },
    { at: "burst", life: 1.6, offset: [0, 2.2, AHEAD - 0.4], node: { kind: "light", color: [1, 0.5, 0.17], distance: 24, intensity: curve([0, 90], [0.06, 70], [0.25, 34], [0.6, 12], [1, 0]) } },

    // It cools; the spires crumble into their own dust.
    { at: ["burst", STAND - 0.85], life: 0, offset: [0, 0.8, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, duration: 0.7, looping: false, rate: 40, maxParticles: 30, shape: { kind: "sphere", radius: 1.7, surface: false }, speed: [0.2, 1], gravity: [0.2, -0.25, 0], drag: 1, lifetime: [1.1, 2.1], rotation: [0, 360], size: [1, 1.8], sizeOverLife: [[0, 0.6], [1, 1.8]],
      color: [0.2, 0.175, 0.155, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 0.75]], [1, [1, 1, 1, 0]]], sheet: smokeSheet, softDistance: 0.6, texture: dust, wind: 1,
    } } },
    { at: ["burst", STAND - 0.75], life: 0, offset: [0, 1.5, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "surface", roughness: 0.95 }, render: { kind: "mesh", mesh: "tetrahedron" }, duration: 0.6, looping: false, rate: 130, maxParticles: 80, shape: { kind: "box", halfExtents: [1.5, 1.4, 1.2] }, speed: [0, 0.8], gravity: [0, -11, 0], lifetime: [1, 1.7], rotation: [0, 360], angularVelocity: [-260, 260],
      size: [0.06, 0.24], sizeOverLife: [[0, 1], [0.8, 1], [1, 0]], color: [0.07, 0.062, 0.056, 1], collision: { against: "depth", bounce: 0.2, friction: 0.7 },
    } } },
    { at: ["burst", 0.1], life: 4.4, offset: [0, 0.6, AHEAD], node: { kind: "light", color: [1, 0.3, 0.07], distance: 9, intensity: curve([0, 0], [0.12, 8], [0.5, 4], [1, 0]) } },
    { at: ["burst", 0.25], life: 0, offset: [0, 0.3, AHEAD], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, duration: 2.2, looping: false, bursts: [{ time: 0, count: 50 }], rate: 26, maxParticles: 110,
      shape: { kind: "cone", angleDegrees: 30, radius: 2.4 }, speed: [0.6, 3], gravity: [0.2, 0.7, 0], drag: 0.8, lifetime: [1.4, 3], size: [0.018, 0.045], noise: { frequency: 0.9, scroll: 0.4, strength: 1.6 },
      colorOverLife: [[0, [6, 2.2, 0.4, 1]], [0.6, [3, 0.7, 0.08, 0.9]], [1, [0.8, 0.1, 0.01, 0]]], texture: spark, wind: 1,
    } } },
    { at: "burst", life: 5.7, offset: [0, 0, AHEAD], node: { kind: "decal", texture: ref("base/vfx/cinematic-realism/textures/scorch"), normal: ref("base/vfx/cinematic-realism/textures/scorch-normal"), size: [9, 1.2, 9], roughness: 0.95, fade: 2, turn: [0, 360], angleFade: 80 } },
  ],
});
