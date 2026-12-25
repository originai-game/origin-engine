import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const rim: [number, number, number][] = Array.from({ length: 8 }, (_, i) => {
  const a = (i / 8) * Math.PI * 2;
  return [Math.cos(a) * 1.1, Math.sin(a) * 1.5, 0];
});

// A door in the air: a line is drawn, it opens, stays while it is wanted, and closes.
export default file.vfx({
  duration: 5, sustain: [1.4, 3.8],
  events: [{ time: 0, name: "draw" }, { time: 0.7, name: "open" }, { time: 3.8, name: "close" }],
  elements: [
    { at: "draw", until: "close", offset: [0, 1.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 260, maxParticles: 400, shape: { kind: "spline", points: rim, closed: true }, speed: [0.3, 0.9], gravity: [0, 0, 0],
      lifetime: [0.4, 1], size: [0.02, 0.05], color: [1.2, 3.2, 6, 1], drag: 1, field: { kind: "curl", strength: 3, frequency: 1.5 }, trail: { lifetime: 0.12 },
    } } },
    // What is behind it: bent, and swirling in.
    { at: "open", until: 5, offset: [0, 1.6, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0, colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 1]] } }, size: [0.73, 1, 1], scale: curve([0, 0], [0.07, 1.5], [0.8, 1.5], [0.92, 0]), effect: {
      look: { kind: "emissive", opacity: 0.85 }, doubleSided: true, color: [0.02, 0.12, 0.5, 1],
      noise: { uv: { tile: [3, 1.5], scroll: [0.15, 0.6] } }, erosion: 0.45, erosionSoftness: 0.5, erosionEdge: { width: 0.12, color: [1, 3, 6, 1] },
    } } },
    { at: "open", until: 5, offset: [0, 1.6, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.2 } }, size: [0.73, 1, 1], scale: curve([0, 0], [0.07, 1.9], [0.8, 1.9], [0.92, 0]), effect: { look: { kind: "distortion", strength: 0.05 }, doubleSided: true } } },
    { at: "open", life: 0.3, offset: [0, 1.6, 0], node: { kind: "glow", color: [2, 5, 9, 1], size: curve([0, 0], [0.2, 2.4], [1, 0]) } },
    { at: "draw", until: 5, offset: [0, 1.6, 0.6], node: { kind: "light", color: [0.25, 0.6, 1], distance: 7, intensity: curve([0, 0], [0.14, 2], [0.18, 9], [0.78, 6], [0.9, 0]) } },
    { at: "close", life: 0.2, offset: [0, 1.6, 0], node: { kind: "glow", color: [2, 5, 9, 1], size: curve([0, 0], [0.7, 1.6], [1, 0]) } },
  ],
});
