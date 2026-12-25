import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// A dash along +Z: streaks of air left behind, the dust it kicks back, the ring it breaks through.
export default file.vfx({ duration: 0.7, events: [{ time: 0, name: "impact" }], elements: [
  ...[[-0.3, 0.5], [0.24, 0.9], [-0.12, 1.35], [0.34, 1.55], [0.05, 0.25]].map(([x, y], i) => ({ at: i * 0.012, life: 0.17, offset: [x, y, -0.4] as [number, number, number], velocity: [0, 0, 20] as [number, number, number], node: { kind: "trail" as const, width: [0.035 + 0.012 * (i % 3), 0] as [number, number], lifetime: 0.2, color: [0.7, 0.9, 1.3, 0.8] as [number, number, number, number], tailColor: [0.3, 0.5, 0.9, 0] as [number, number, number, number], look: { kind: "emissive" as const } } })),
  { life: 0.3, offset: [0, 0.95, 0.5], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.55 } }, scale: curve([0, 0.3], [0.4, 1.1], [1, 1.5]), effect: { look: { kind: "distortion", strength: 0.07 }, doubleSided: true, alpha: curve([0, 1], [1, 0]) } } },
  { life: 0.12, offset: [0, 0.1, 0], rotate: [-70, 0, 0], velocity: [0, 0, 14], node: { kind: "emitter", asset: { look: { kind: "medium" }, looping: false, rate: 110, maxParticles: 18, duration: 0.12, shape: { kind: "cone", angleDegrees: 22, radius: 0.12 }, speed: [1, 3], drag: 4, gravity: [0, 0.3, 0], lifetime: [0.35, 0.7], size: [0.22, 0.4], sizeOverLife: [[0, 0.5], [1, 2.4]], rotation: [0, 360], color: [0.5, 0.42, 0.33, 0.65], colorOverLife: fade, effect: puff } } },
  { life: 0.2, offset: [0, 0.8, 0], node: { kind: "wind", push: "outward", strength: 9, radius: 2.4 } },
] });
