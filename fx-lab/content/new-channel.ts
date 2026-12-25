import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const lie = [90, 0, 0] as [number, number, number];

// Frost breath. The origin is the hand or the mouth, about 1.2 m up; it blows along +Z.
// Breath drawn in, a jet held between `hold` and `release` for as long as the game wants, then let go.
export default file.vfx({
  duration: 2.6,
  events: [{ time: 0, name: "inhale" }, { time: 0.35, name: "blow" }, { time: 0.9, name: "hold" }, { time: 1.9, name: "release" }],
  sustain: [0.9, 1.9],
  elements: [
    // Inhale.
    { at: "inhale", until: "blow", node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 90, maxParticles: 60, shape: { kind: "sphere", radius: 0.9, surface: true }, speed: [-2.8, -2.2], lifetime: [0.25, 0.34],
      size: [0.02, 0.04], color: [0.9, 2, 2.6, 1], align: { kind: "velocity", stretch: 0.05 }, space: "local",
    } } },
    // The source.
    { at: "inhale", until: "release", node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 30, rateOverTime: [[0, 0.3], [0.15, 1], [1, 1]], duration: 2, maxParticles: 12, shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0], softDistance: 0, space: "local",
      lifetime: [0.2, 0.26], size: [0.2, 0.42], color: [0.3, 0.7, 0.95, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.5, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: "inhale", until: "release", offset: [0, 0.3, 0.9], node: { kind: "light", color: [0.55, 0.85, 1], distance: 7, intensity: curve([0, 0], [0.2, 5], [1, 5]) } },
    { at: "blow", until: "release", offset: [0, 0.4, 3.6], node: { kind: "light", color: [0.55, 0.85, 1], distance: 6, intensity: curve([0, 0], [0.2, 6], [1, 6]) } },
    // The jet: a cone of streaming cold.
    { at: "blow", until: "release", node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.08, height: [1, 0], colors: [[1, 1, 1, 0], [1, 1, 1, 0.45], [1, 1, 1, 0.9]] } },
      size: [0.6, 0.6, 4.4], scale: curve([0, 0.1], [0.15, 1], [1, 1]),
      effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.3, 0.7, 1, 1], erosion: 0.55, erosionSoftness: 0.4, fresnel: { power: 1.5, invert: true }, noise: { uv: { tile: [7, 1.5], scroll: [0.15, 2.2] } } } } },
    { at: "release", life: 0.28, node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.08, height: [1, 0], colors: [[1, 1, 1, 0], [1, 1, 1, 0.45], [1, 1, 1, 0.9]] } },
      size: [0.6, 0.6, 4.4], scale: curve([0, 1], [1, 1.1]),
      effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.3, 0.7, 1, 1], alpha: curve([0, 1], [1, 0]), erosion: curve([0, 0.55], [1, 1]), erosionSoftness: 0.4, fresnel: { power: 1.5, invert: true }, noise: { uv: { tile: [7, 1.5], scroll: [0.15, 2.2] } } } } },
    // Its mist.
    { at: "blow", until: "release", rotate: lie, node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 110, maxParticles: 150, shape: { kind: "cone", angleDegrees: 9, radius: 0.05 }, speed: [7, 9.5], drag: 1.6, gravity: [0, -0.8, 0],
      lifetime: [0.7, 1.2], size: [0.28, 0.4], sizeOverLife: [[0, 0.4], [0.3, 2], [1, 5]], rotation: [0, 360], angularVelocity: [-40, 40],
      color: [0.82, 0.92, 1, 0.8], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 0.8]], [0.6, [1, 1, 1, 0.65]], [1, [1, 1, 1, 0]]],
    } } },
    // Rime where it settles: 1.2 m below the hand.
    { at: ["blow", 0.3], until: "release", offset: [0, -1.17, 4.2], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 120, maxParticles: 240, shape: { kind: "box", halfExtents: [0.9, 0, 1.7] }, speed: [0, 0], gravity: [0, 0, 0], lifetime: [1.2, 2], size: [1, 1.8], softDistance: 0,
      align: { kind: "facing", normal: [0, 1, 0] }, rotation: [0, 360], color: [0.9, 0.96, 1, 0.45], colorOverLife: [[0, [1, 1, 1, 0]], [0.25, [1, 1, 1, 1]], [0.7, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]],
    } } },
    // Ice in it: splinters, lit, and glints.
    { at: "blow", until: "release", rotate: lie, node: { kind: "emitter", asset: {
      look: { kind: "surface", roughness: 0.15, translucency: 0.6 }, render: { kind: "mesh", mesh: "tetrahedron" }, rate: 45, maxParticles: 60,
      shape: { kind: "cone", angleDegrees: 8, radius: 0.08 }, speed: [8, 13], drag: 0.8, gravity: [0, -5, 0], lifetime: [0.5, 0.9], size: [0.03, 0.09],
      heightOverLife: [[0, 2.4], [1, 2.4]], rotation: [0, 360], angularVelocity: [-500, 500], color: [0.7, 0.88, 1, 1], sizeOverLife: [[0, 1], [0.8, 1], [1, 0]],
      collision: { against: "depth", bounce: 0.3 },
    } } },
    { at: "blow", until: "release", rotate: lie, node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 70, maxParticles: 90, shape: { kind: "cone", angleDegrees: 11, radius: 0.06 }, speed: [7, 13], drag: 1.2, gravity: [0, -1.5, 0],
      lifetime: [0.4, 1], size: [0.012, 0.03], align: { kind: "velocity", stretch: 0.03 }, color: [2, 3.6, 4.4, 1], noise: { strength: 6, frequency: 1 },
    } } },
    // Let go: the last of it hangs and sinks.
    { at: "release", life: 0.1, rotate: lie, node: { kind: "emitter", asset: {
      look: { kind: "medium" }, looping: false, rate: 0, bursts: [{ time: 0, count: 9 }], maxParticles: 9, shape: { kind: "cone", angleDegrees: 25, radius: 0.1 }, speed: [0.8, 3], drag: 2.5,
      gravity: [0, -0.5, 0], lifetime: [0.7, 1.3], size: [0.3, 0.5], sizeOverLife: [[0, 0.6], [1, 2.6]], rotation: [0, 360], color: [0.82, 0.92, 1, 0.35], colorOverLife: [[0, [1, 1, 1, 0]], [0.15, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: "release", life: 0.4, offset: [0, 0.4, 2.8], node: { kind: "light", color: [0.55, 0.85, 1], distance: 7, intensity: curve([0, 8], [1, 0]) } },
  ],
});
