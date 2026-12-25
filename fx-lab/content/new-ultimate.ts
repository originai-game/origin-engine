import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const flat = [-90, 0, 0] as [number, number, number];
const spires = { kind: "spikes", count: 17, spread: 360, height: [1, 5.4], radius: [0.4, 2.4], width: [0.5, 1.3], lean: [6, 38], jag: 0.8, broken: 0.5, seed: 11 } as const;
const outer = { kind: "spikes", count: 26, spread: 360, height: [0.5, 1.9], radius: [3.4, 5], width: [0.35, 0.8], lean: [18, 42], jag: 0.8, broken: 0.6, seed: 23 } as const;
const rifts = { kind: "cracks", count: 11, spread: 360, length: [3, 6.5], width: 0.3, branches: 3, jag: 0.7, seed: 3 } as const;

// The mountain wakes. The origin is on the ground where it breaks open.
// Gather: the ground splits and is drawn in. Hold: all of it stops round one white point.
// Impact: basalt and fire. Fade: the rock cools, smokes and crumbles.
export default file.vfx({
  duration: 5.2,
  events: [{ time: 0, name: "gather" }, { time: 1.4, name: "hold" }, { time: 1.65, name: "impact" }, { time: 2.7, name: "fade" }],
  elements: [
    // --- Gather
    { at: "gather", until: "hold", offset: [0, 0.03, 0], node: { kind: "mesh", shape: rifts, scale: curve([0, 0.05], [0.4, 0.62], [1, 0.9]),
      effect: { look: { kind: "emissive" }, doubleSided: true, color: [3.4, 0.36, 0.025, 1], intensity: curve([0, 0], [0.3, 0.5], [1, 1.4]) } } },
    { at: "gather", until: ["hold", -0.1], offset: [0, 0.2, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 190, rateOverTime: [[0, 0.25], [1, 1]], duration: 1.3, maxParticles: 200, shape: { kind: "sphere", radius: 5, surface: true }, speed: [-5, -4], lifetime: [0.7, 1],
      size: [0.03, 0.07], color: [6, 1.8, 0.3, 1], align: { kind: "velocity", stretch: 0.06 }, attractors: [{ position: [0, 1.6, 0], strength: 18, radius: 6, swirl: 14 }], drag: 1.2,
    } } },
    { at: "gather", until: ["hold", -0.1], node: { kind: "emitter", asset: {
      look: { kind: "surface", roughness: 1 }, render: { kind: "mesh", mesh: "tetrahedron" }, rate: 46, maxParticles: 70, shape: { kind: "box", halfExtents: [3, 0, 3] }, speed: [0.2, 0.6], gravity: [0, 2.6, 0],
      lifetime: [0.9, 1.4], size: [0.08, 0.36], rotation: [0, 360], angularVelocity: [-120, 120], color: [0.13, 0.115, 0.105, 1], sizeOverLife: [[0, 0], [0.1, 1], [0.9, 1], [1, 0]],
    } } },
    { at: "gather", until: "hold", node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 40, maxParticles: 60, shape: { kind: "sphere", radius: 4, surface: true }, speed: [-3.4, -2.6], lifetime: [0.8, 1.1], size: [0.7, 1.2], rotation: [0, 360],
      gravity: [0, 0, 0], color: [0.75, 0.65, 0.56, 0.75], colorOverLife: [[0, [1, 1, 1, 0]], [0.4, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    // The core: rock pressed into a ball, molten in its seams.
    { at: "gather", until: "hold", offset: [0, 1.6, 0], node: { kind: "solid", shape: { kind: "sphere" }, scale: curve([0, 0], [0.5, 0.45], [0.9, 1.2], [1, 1.25]), spin: [0, 160, 0], surface: { color: [0.13, 0.115, 0.105], roughness: 0.8 } } },
    { at: "gather", until: "hold", offset: [0, 1.6, 0], node: { kind: "mesh", shape: { kind: "sphere" }, scale: curve([0, 0], [0.5, 0.46], [0.9, 1.22], [1, 1.27]), spin: [0, 160, 0],
      effect: { look: { kind: "emissive" }, color: [6, 0.7, 0.05, 1], intensity: curve([0, 0.6], [1, 2]), erosion: curve([0, 0.7], [1, 0.5]), erosionSoftness: 0.2, noise: { uv: { tile: [12, 7] } } } } },
    { at: "gather", until: "hold", offset: [0, 1.6, 0], node: { kind: "light", color: [1, 0.4, 0.1], distance: 11, intensity: curve([0, 0], [0.6, 14], [1, 45]) } },
    { at: "gather", until: "hold", node: { kind: "wind", strength: -8, radius: 7 } },
    { at: ["hold", -0.6], node: { kind: "shake", trauma: 0.25 } },
    // --- Hold
    { at: "hold", until: "impact", node: { kind: "hit-stop" } },
    { at: "hold", until: "impact", offset: [0, 1.6, 0], node: { kind: "screen", brightness: -0.13, saturation: -0.45, contrast: 0.15, vignette: 0.7, lens: curve([0, 0], [1, -0.25]) } },
    { at: "hold", until: "impact", offset: [0, 1.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 1 }], maxParticles: 1, shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0], softDistance: 0,
      lifetime: [0.25, 0.25], size: [2.4, 2.4], sizeOverLife: [[0, 1], [0.35, 0.3], [1, 0.2]], color: [20, 9, 3, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.9, [1, 1, 1, 1]], [1, [1, 1, 1, 1]]],
    } } },
    { at: "hold", until: "impact", offset: [0, 0.03, 0], node: { kind: "mesh", shape: rifts, scale: 0.9, effect: { look: { kind: "emissive" }, doubleSided: true, color: [9, 2.6, 0.5, 1] } } },
    { at: "hold", until: "impact", offset: [0, 1.6, 0], node: { kind: "mesh", faceCamera: true, shape: { kind: "rays", count: 26, length: [1, 5], width: 0.07, seed: 2 }, scale: curve([0, 1.1], [0.5, 0.5], [1, 0.1]),
      effect: { look: { kind: "emissive" }, doubleSided: true, color: [6, 2, 0.4, 1], alpha: curve([0, 0.8], [1, 0.5]) } } },
    // --- Impact
    { at: "impact", life: 0.13, offset: [0, 1.6, 0], node: { kind: "screen", flash: curve([0, 0.5], [0.3, 0], [1, 0]), color: [1, 0.8, 0.55], blur: curve([0, 0.35], [1, 0]), aberration: curve([0, 6], [1, 0]) } },
    { at: "impact", node: { kind: "shake", trauma: 0.95 } },
    { at: "impact", life: 0.4, node: { kind: "slow-motion", pace: curve([0, 0.15], [0.5, 0.2], [1, 1]) } },
    { at: "impact", life: 0.8, offset: [0, 2.2, 0], node: { kind: "light", color: [1, 0.5, 0.18], distance: 22, intensity: curve([0, 160], [0.25, 70], [1, 0]) } },
    { at: "impact", life: 0.1, offset: [0, 1.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 1 }], maxParticles: 1, shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0], softDistance: 0,
      lifetime: [0.26, 0.26], size: [17, 17], sizeOverLife: [[0, 0.6], [0.3, 1], [1, 0]], color: [2.6, 0.7, 0.12, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.9, [1, 1, 1, 1]], [1, [1, 1, 1, 1]]],
    } } },
    // Rock, and the melt that runs off it.
    { at: "impact", until: ["fade", 1.75], node: { kind: "solid", shape: spires, scale: curve([0, 0.1], [0.035, 1.06], [0.06, 1], [0.84, 1], [1, 0.7]), fade: 0.45, surface: { color: [0.13, 0.115, 0.105], roughness: 0.8 } } },
    { at: "impact", until: ["fade", 0.9], node: { kind: "mesh", shape: spires, scale: curve([0, 0.1], [0.055, 1.065], [0.09, 1.006], [1, 1.006]),
      effect: { look: { kind: "emissive" }, color: [3.6, 0.36, 0.02, 1], erosion: curve([0, 0.3], [0.1, 0.52], [0.4, 0.66], [1, 1]), erosionSoftness: 0.22, noise: { uv: { tile: [7, 3] } } } } },
    { at: "impact", until: ["fade", 1.9], offset: [0, 0.03, 0], node: { kind: "mesh", shape: rifts, scale: curve([0, 0.9], [0.05, 1.15], [1, 1.15]),
      effect: { look: { kind: "emissive" }, doubleSided: true, color: [3.8, 0.4, 0.025, 1], intensity: curve([0, 2], [0.3, 1], [1, 0]) } } },
    { at: ["impact", 0.1], until: ["fade", 1.75], node: { kind: "solid", shape: outer, scale: curve([0, 0.3], [0.03, 1.08], [0.06, 1], [0.84, 1], [1, 0.7]), fade: 0.45, surface: { color: [0.13, 0.115, 0.105], roughness: 0.8 } } },
    { at: "impact", life: 0.5, node: { kind: "shaft", color: [3, 0.5, 0.05, 1], height: 13, radius: [1, 2.4], fade: [0.05, 0.9], rise: 16, streaks: 0.6, brightness: curve([0, 1], [0.25, 0.7], [1, 0]) } },
    // Fire, and the smoke it lights from inside.
    { at: "impact", life: 0.22, offset: [0, 0.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive", opacity: 0.35 }, looping: false, rate: 130, bursts: [{ time: 0, count: 26 }], maxParticles: 60, shape: { kind: "cone", angleDegrees: 38, radius: 0.8 }, speed: [5, 13], drag: 3.2, gravity: [0, 2, 0],
      lifetime: [0.3, 0.65], size: [0.7, 1.5], sizeOverLife: [[0, 0.4], [0.3, 1.2], [1, 1.7]], rotation: [0, 360], color: [2.2, 0.42, 0.05, 1],
      colorOverLife: [[0, [1.6, 1.8, 2, 1]], [0.3, [1, 0.8, 0.6, 1]], [1, [0.3, 0.08, 0.03, 0]]],
    } } },
    { at: "impact", life: 0.3, offset: [0, 0.8, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, looping: false, rate: 90, bursts: [{ time: 0, count: 36 }], maxParticles: 70, shape: { kind: "cone", angleDegrees: 34, radius: 1.1 }, speed: [4, 16], drag: 2.4, gravity: [0, 1.2, 0],
      lifetime: [1.4, 3], size: [1.5, 2.8], sizeOverLife: [[0, 0.4], [0.25, 1.3], [1, 2.2]], rotation: [0, 360], angularVelocity: [-30, 30], color: [0.26, 0.22, 0.2, 0.85],
      colorOverLife: [[0, [1, 1, 1, 0]], [0.08, [1, 1, 1, 1]], [0.5, [0.7, 0.7, 0.7, 0.8]], [1, [0.6, 0.6, 0.6, 0]]],
    } } },
    // Air.
    { at: "impact", life: 0.55, offset: [0, 0.12, 0], rotate: flat, node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.75 } }, scale: curve([0, 1], [0.3, 6.5], [1, 10]),
      effect: { look: { kind: "distortion", strength: 0.09 }, doubleSided: true, alpha: curve([0, 1], [1, 0]) } } },
    { at: "impact", life: 0.4, node: { kind: "wind", strength: 24, radius: curve([0, 1], [1, 14]), band: 3 } },
    // Dust along the ground: it slides out where gravity presses it down.
    { at: "impact", life: 0.12, offset: [0, 0.5, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, looping: false, rate: 0, bursts: [{ time: 0, count: 80 }], maxParticles: 80, shape: { kind: "cone", angleDegrees: 88, radius: 1.5 }, speed: [9, 17], drag: 1.8, gravity: [0, -28, 0],
      collision: { against: "depth", bounce: 0, friction: 0 }, softDistance: 0.4, lifetime: [0.9, 2.2], size: [2, 3.4], sizeOverLife: [[0, 0.4], [0.3, 1.2], [1, 2]], rotation: [0, 360],
      color: [0.8, 0.7, 0.6, 0.9], colorOverLife: [[0, [1, 1, 1, 0]], [0.06, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.6]], [1, [1, 1, 1, 0]]],
    } } },
    // What it throws.
    { at: "impact", life: 3, node: { kind: "debris", count: 60, size: [0.08, 0.42], speed: [6, 15], spread: 55, radius: 1.4, bounce: 0.25, surface: { color: [0.13, 0.115, 0.105], roughness: 0.9 } } },
    { at: "impact", life: 0.1, offset: [0, 0.5, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 150 }], maxParticles: 150, shape: { kind: "cone", angleDegrees: 62, radius: 0.8 }, speed: [6, 19], drag: 0.9, gravity: [0, -9.8, 0],
      lifetime: [0.7, 1.7], size: [0.035, 0.09], align: { kind: "velocity", stretch: 0.045 }, color: [9, 2.8, 0.45, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.6, [1, 0.6, 0.4, 1]], [1, [0.4, 0.1, 0.05, 0]]], collision: { against: "depth", bounce: 0.3 },
    } } },
    { at: "impact", life: 0.1, offset: [0, 0.8, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive", opacity: 1 }, align: { kind: "velocity", stretch: 0.03 }, looping: false, rate: 0, bursts: [{ time: 0, count: 12 }], maxParticles: 12, shape: { kind: "cone", angleDegrees: 48, radius: 0.8 },
      speed: [9, 15], gravity: [0, -9.8, 0], lifetime: [1, 1.7], size: [0.14, 0.3], color: [7, 0.9, 0.06, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.8, [0.5, 0.4, 0.4, 1]], [1, [0.2, 0.1, 0.1, 0]]],
      trail: { lifetime: 0.35, width: 0.7 },
    } } },
    // --- Fade: it smokes and cools, then the rock gives way.
    { at: ["impact", 0.6], until: ["fade", 1.9], offset: [0, 1, 0], node: { kind: "light", color: [1, 0.32, 0.07], distance: 10, intensity: curve([0, 0], [0.15, 16], [1, 0]) } },
    { at: ["fade", 1.25], life: 1, node: { kind: "debris", count: 40, size: [0.08, 0.4], speed: [0.4, 2], spread: 180, radius: 2, surface: { color: [0.13, 0.115, 0.105], roughness: 0.9 } } },
    { at: ["fade", 1.2], life: 0.4, offset: [0, 0.7, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 60, maxParticles: 30, shape: { kind: "sphere", radius: 1.8 }, speed: [0.4, 1.4], drag: 1, gravity: [0, -0.4, 0], lifetime: [0.7, 1.3], size: [1.2, 2.2], rotation: [0, 360],
      color: [0.75, 0.66, 0.57, 0.9], colorOverLife: [[0, [1, 1, 1, 0]], [0.25, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: ["impact", 0.15], until: ["fade", 0.9], offset: [0, 1, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 26, maxParticles: 60, shape: { kind: "sphere", radius: 1.4 }, speed: [0.6, 1.6], drag: 0.7, gravity: [0, 1.6, 0], lifetime: [1.3, 2.1], size: [1.1, 1.9], sizeOverLife: [[0, 0.5], [1, 2.2]],
      rotation: [0, 360], angularVelocity: [-20, 20], color: [0.12, 0.11, 0.105, 0.8], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: ["impact", 0.3], until: ["fade", 1.2], offset: [0, 0.4, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 45, maxParticles: 100, shape: { kind: "sphere", radius: 2.6 }, speed: [0.2, 0.8], gravity: [0, 1.4, 0], lifetime: [1, 2], size: [0.02, 0.05], color: [6, 1.6, 0.25, 1], noise: { strength: 5, frequency: 0.7 },
    } } },
  ],
});
