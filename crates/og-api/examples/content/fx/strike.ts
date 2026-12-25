import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

const SPIRES = { kind: "spikes", count: 11, spread: 360, height: [0.6, 2.6], radius: [0.1, 0.9], width: [0.25, 0.5], lean: [4, 40], seed: 4 } as const;

// A spell in four beats. What belongs to a beat starts at its event, so moving the
// event moves all of it; `og preview vfx` shows a frame of each and what it costs.
export default file.vfx({
  duration: 2.4,
  events: [{ time: 0, name: "gather" }, { time: 0.6, name: "strike" }, { time: 0.7, name: "burst" }, { time: 1.3, name: "fade" }],
  elements: [
    // Gather: motes drawn in to a light that grows.
    { until: "strike", offset: [0, 0.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 90, maxParticles: 90, lifetime: [0.4, 0.6], size: [0.02, 0.05], color: [1, 3, 6, 1],
      shape: { kind: "sphere", radius: 1.6 }, attractors: [{ position: [0, 0, 0], strength: 14, radius: 3 }],
    } } },
    { until: "strike", offset: [0, 0.6, 0], node: { kind: "light", color: [0.3, 0.6, 1], distance: 6, intensity: curve([0, 0], [1, 9]) } },
    // Strike: one instant, held. A white point, the picture darkened round it.
    { at: "strike", life: 0.1, node: { kind: "hit-stop" } },
    { at: "strike", life: 0.1, offset: [0, 0.6, 0], node: { kind: "screen", brightness: -0.06, saturation: -0.4, vignette: 0.6 } },
    { at: "strike", life: 0.12, offset: [0, 0.6, 0], node: { kind: "glow", color: [1.1, 1.5, 2, 1], size: curve([0, 1.6], [0.8, 0.3], [1, 0]) } },
    // Burst: the main shape, what lights and glows on it, the air it pushes out, what it throws.
    { at: "burst", life: 1.5, node: { kind: "solid", shape: SPIRES, scale: curve([0, 0.1], [0.05, 1.08], [0.1, 1], [1, 1]), fade: 0.5, surface: { color: [0.16, 0.28, 0.42], roughness: 0.25 } } },
    { at: "burst", life: 1.2, node: { kind: "mesh", shape: SPIRES, scale: curve([0, 0.1], [0.0625, 1.09], [0.125, 1.01], [1, 1.01]),
      effect: { look: { kind: "emissive" }, color: [0.3, 1.2, 4, 1], erosion: curve([0, 0.1], [0.3, 0.55], [1, 1]), erosionSoftness: 0.25, noise: { uv: { tile: [5, 2] } } } } },
    { at: "burst", life: 0.12, node: { kind: "screen", flash: curve([0, 0.12], [1, 0]), color: [0.7, 0.85, 1], blur: curve([0, 0.2], [1, 0]) } },
    { at: "burst", life: 0.35, offset: [0, 0.1, 0], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring" }, scale: curve([0, 0.4], [1, 3.4]),
      effect: { look: { kind: "distortion", strength: 0.06 }, doubleSided: true, alpha: curve([0, 1], [1, 0]) } } },
    { at: "burst", life: 1.6, node: { kind: "debris", count: 14, speed: [2, 5] } },
    { at: "burst", node: { kind: "shake", trauma: 0.45 } },
    { at: "burst", life: 0.9, offset: [0, 1, 0], node: { kind: "light", color: [0.3, 0.6, 1], distance: 9, intensity: curve([0, 40], [0.2, 14], [1, 0]) } },
    // Fade: smoke that thins out.
    { at: "burst", until: "fade", node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 22, maxParticles: 40, lifetime: [0.7, 1.1], size: [0.5, 0.9], speed: [0.2, 0.8], color: [0.3, 0.33, 0.38, 0.5],
      shape: { kind: "sphere", radius: 0.6 }, colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
  ],
});
