import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// A spell in four beats. What belongs to a beat starts at its event, so moving the
// event moves all of it; `og preview vfx` shows a frame of each and what it costs.
export default file.vfx({
  duration: 2.4,
  events: [{ time: 0, name: "gather" }, { time: 0.6, name: "strike" }, { time: 0.7, name: "burst" }, { time: 1.3, name: "fade" }],
  elements: [
    // Gather: motes drawn in to a light that grows.
    { until: "strike", node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 90, maxParticles: 90, lifetime: [0.4, 0.6], size: [0.02, 0.05], color: [1, 3, 6, 1],
      shape: { kind: "sphere", radius: 1.6 }, attractors: [{ position: [0, 0, 0], strength: 14, radius: 3 }],
    } } },
    { until: "strike", node: { kind: "light", color: [0.3, 0.6, 1], distance: 6, intensity: curve([0, 0], [1, 9]) } },
    // Strike: one instant, held. A white point, the picture pushed in.
    { at: "strike", life: 0.09, node: { kind: "hit-stop" } },
    { at: "strike", life: 0.1, node: { kind: "screen", flash: curve([0, 0.15], [1, 0]), blur: 0.3 } },
    { at: "strike", life: 0.12, node: { kind: "glow", color: [4, 6, 9, 1], size: curve([0, 0.3], [0.3, 1.4], [1, 0]) } },
    // Burst: the main shape, the air it pushes out, what it throws.
    { at: "burst", life: 0.5, node: { kind: "mesh", shape: { kind: "spikes", count: 13, spread: 300, seed: 4 }, scale: curve([0, 0.2], [0.2, 0.9], [1, 1]),
      effect: { look: { kind: "emissive" }, color: [0.3, 1.2, 4, 1], erosion: curve([0, 0], [0.4, 0.2], [1, 1]) } } },
    { at: "burst", life: 0.35, rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring" }, scale: curve([0, 0.4], [1, 3.4]),
      effect: { look: { kind: "distortion", strength: 0.06 }, doubleSided: true, alpha: curve([0, 1], [1, 0]) } } },
    { at: "burst", life: 1.6, node: { kind: "debris", count: 14 } },
    { at: "burst", node: { kind: "shake", trauma: 0.45 } },
    { at: "burst", life: 0.5, node: { kind: "light", color: [0.3, 0.6, 1], distance: 9, intensity: curve([0, 30], [1, 0]) } },
    // Fade: smoke that thins out.
    { at: "burst", until: "fade", node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 22, maxParticles: 40, lifetime: [0.7, 1.1], size: [0.5, 0.9], speed: [0.2, 0.8], color: [0.3, 0.33, 0.38, 0.5],
      shape: { kind: "sphere", radius: 0.6 }, colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
  ],
});
