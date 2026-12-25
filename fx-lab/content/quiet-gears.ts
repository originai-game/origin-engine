import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// An old machine wakes: it jolts, sheds its dust, grinds, and its seams light one after another.
export default file.vfx({
  duration: 3.6,
  events: [{ time: 0.3, name: "jolt" }, { time: 0.9, name: "turn" }, { time: 2, name: "lit" }],
  elements: [
    { at: "jolt", node: { kind: "shake", trauma: 0.25 } },
    { at: "jolt", life: 0.5, offset: [0, 1.4, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 160, maxParticles: 120, shape: { kind: "box", halfExtents: [1.1, 0.05, 0.3] }, speed: [0, 0.2], gravity: [0, -1.6, 0], drag: 1.2,
      lifetime: [0.9, 1.5], size: [0.35, 0.7], sizeOverLife: [[0, 0.4], [1, 1.6]], rotation: [0, 360], color: [0.62, 0.55, 0.45, 0.9], colorOverLife: [[0, [1, 1, 1, 0]], [0.15, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: "jolt", offset: [0, 1.2, 0], life: 2.4, node: { kind: "debris", count: 16, size: [0.04, 0.12], speed: [0.2, 1.2], spread: 180, radius: 0.9 } },
    { at: "turn", until: "lit", offset: [0.9, 0.2, 0.2], rotate: [0, 0, 60], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 130, maxParticles: 160, shape: { kind: "cone", angleDegrees: 14, radius: 0.03 }, speed: [3, 6], gravity: [0, -9.8, 0], drag: 0.6, rateOverTime: [[0, 0.2], [0.5, 1], [1, 0]], duration: 1.1,
      lifetime: [0.3, 0.7], size: [0.012, 0.025], align: { kind: "velocity", stretch: 0.03 }, color: [6, 2.6, 0.6, 1], collision: { against: "depth", bounce: 0.4 },
    } } },
    ...[0, 1, 2, 3, 4].map((i) => ({ at: ["lit", i * 0.14] as [string, number], until: 3.6, offset: [(i - 2) * 0.45, 0.7, 0.1] as [number, number, number], node: { kind: "mesh" as const, shape: { kind: "box" as const }, size: [0.05, 1.1, 0.02] as [number, number, number], effect: {
      look: { kind: "emissive" as const }, color: [0.5, 2.2, 1.9, 1] as [number, number, number, number], alpha: curve([0, 0], [0.06, 1], [0.12, 0.25], [0.2, 1], [0.8, 1], [1, 0]),
    } } })),
    { at: "lit", until: 3.6, offset: [0, 0.5, 0.6], node: { kind: "light", color: [0.4, 1, 0.9], distance: 5, intensity: curve([0, 0], [0.5, 5], [0.8, 5], [1, 0]) } },
  ],
});
