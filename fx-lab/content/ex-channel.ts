import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// A flame held as long as the button is: the origin is the hand, about 1.2 m up, and it blows
// along +Z. The game spawns it, and lets go with `world.set(e, og.Vfx, { stopTick: world.tick })`.
export default file.vfx({
  duration: 1.8,
  events: [{ time: 0, name: "draw" }, { time: 0.3, name: "hold" }, { time: 1.1, name: "release" }],
  sustain: [0.3, 1.1],
  elements: [
    // Draw: it comes in before the part that repeats.
    { at: "draw", until: "hold", node: { kind: "light", color: [1, 0.45, 0.12], distance: 7, intensity: curve([0, 0], [1, 12]) } },
    // Hold: emitters that span it run on without a seam, and what has a curve ends as it began.
    { at: "draw", until: "release", rotate: [90, 0, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive", opacity: 0.3 }, rate: 120, maxParticles: 110, shape: { kind: "cone", angleDegrees: 7, radius: 0.04 }, speed: [7, 9], drag: 1.8, gravity: [0, 1.5, 0],
      lifetime: [0.4, 0.75], size: [0.22, 0.32], sizeOverLife: [[0, 0.3], [1, 4]], rotation: [0, 360], angularVelocity: [-160, 160], color: [2.6, 0.7, 0.12, 1],
      colorOverLife: [[0, [1, 1.3, 1.8, 0]], [0.12, [1, 1, 1, 1]], [0.6, [0.7, 0.4, 0.3, 0.7]], [1, [0.2, 0.08, 0.05, 0]]],
      effect: { erosion: curve([0, 0.1], [1, 0.75]), erosionSoftness: 0.35, noise: { uv: { tile: [1.5, 1.5], scroll: [0.3, 0.6] } } },
    } } },
    { at: "draw", until: "release", rotate: [90, 0, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 45, maxParticles: 60, shape: { kind: "cone", angleDegrees: 12, radius: 0.05 }, speed: [6, 12], drag: 1.1, gravity: [0, 1, 0],
      lifetime: [0.5, 1.1], size: [0.015, 0.035], align: { kind: "velocity", stretch: 0.03 }, color: [9, 2.8, 0.45, 1], noise: { strength: 6, frequency: 1 },
    } } },
    { at: "hold", until: "release", offset: [0, 0.2, 1.6], node: { kind: "light", color: [1, 0.45, 0.12], distance: 7, intensity: curve([0, 12], [0.3, 15], [0.6, 11], [1, 12]) } },
    // Release: what is left of it, played once the game lets go.
    { at: "release", life: 0.5, offset: [0, 0.2, 1.6], node: { kind: "light", color: [1, 0.35, 0.08], distance: 7, intensity: curve([0, 12], [1, 0]) } },
    { at: "release", life: 0.25, rotate: [90, 0, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 60, maxParticles: 20, shape: { kind: "cone", angleDegrees: 14, radius: 0.06 }, speed: [1, 3.5], drag: 2, gravity: [0, 0.9, 0],
      lifetime: [0.7, 1.2], size: [0.25, 0.4], sizeOverLife: [[0, 0.5], [1, 2.6]], rotation: [0, 360], color: [0.2, 0.18, 0.17, 0.5],
      colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
  ],
});
