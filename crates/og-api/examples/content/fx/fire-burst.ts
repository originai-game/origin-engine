import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// One frame of the simulation after another, over the particle's whole life: 64 frames × 2 steps / 60.
const card = {
  maxParticles: 1, looping: false, rate: 0, bursts: [{ time: 0, count: 1 }], shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0],
  lifetime: [128 / 60, 128 / 60], size: [5.4, 5.4], align: { kind: "upright", axis: [0, 1, 0] }, softDistance: 0.4,
  sheet: { columns: 8, rows: 8, mode: { kind: "life" }, blend: true },
} as const;

// A simulated burst of fire: the smoke takes the scene's light, the fire inside it gives its own.
// The fire burns out first (its colorOverLife) and leaves the smoke.
export default file.vfx({
  duration: 2.4,
  events: [{ time: 0, name: "burst" }, { time: 0.7, name: "smoke" }],
  elements: [
    { offset: [0, 1.5, 0], node: { kind: "emitter", seed: 1, asset: { ...card, texture: ref("base/textures/fire-burst"), look: { kind: "medium" },
      colorOverLife: [[0, [1, 1, 1, 1]], [0.65, [1, 1, 1, 0.9]], [1, [1, 1, 1, 0]]] } } },
    { offset: [0, 1.5, 0], node: { kind: "emitter", seed: 1, asset: { ...card, texture: ref("base/textures/fire-burst#emission"), look: { kind: "emissive", opacity: 0 }, color: [110, 80, 50, 1],
      colorOverLife: [[0, [1, 1, 1, 1]], [0.2, [0.8, 0.6, 0.5, 1]], [0.45, [0.2, 0.09, 0.05, 1]], [0.65, [0, 0, 0, 1]]] } } },
    // Rays thrown up out of it, in a fan about +Y that turns to the camera.
    { life: 0.18, offset: [0, 0.3, 0], node: { kind: "mesh", along: [0, 1, 0], shape: { kind: "rays", count: 18, spread: 130, inner: 0.2, length: [0.5, 3.2], width: 0.07 },
      scale: curve([0, 0.3], [0.3, 1], [1, 1.1]), effect: { look: { kind: "emissive" }, doubleSided: true, color: [7, 3.2, 1, 1], alpha: curve([0, 1], [1, 0]) } } },
    { life: 1, offset: [0, 0.9, 0], node: { kind: "light", color: [1, 0.36, 0.08], distance: 8, intensity: curve([0, 6], [0.25, 2], [0.5, 0]) } },
    { node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 40 }], maxParticles: 40, shape: { kind: "cone", angleDegrees: 55, radius: 0.15 }, speed: [3, 9], drag: 1.2, gravity: [0, -7, 0],
      lifetime: [0.4, 1.1], size: [0.015, 0.04], align: { kind: "velocity", stretch: 0.03 }, color: [9, 2.8, 0.45, 1], collision: { against: "colliders", bounce: 0.4 },
    } } },
  ],
});
