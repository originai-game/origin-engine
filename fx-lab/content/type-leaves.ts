import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// Leaves let go of overhead: each turns over as it falls (its height closes and opens) and slides from side to side.
export default file.vfx({ duration: 4, looping: true, elements: [
  { life: 4, offset: [0, 3.2, 0], node: { kind: "emitter", asset: { look: { kind: "medium" }, texture: ref("base/leaf"), rate: 7, prewarm: true, maxParticles: 45, shape: { kind: "box", halfExtents: [2.2, 0.3, 1.2] }, speed: [0.1, 0.3], spread: 180, drag: 1.6, gravity: [0.25, -1.3, 0], wind: 0.5,
    noise: { strength: 3.2, frequency: 0.5, scroll: 0.2 }, lifetime: [3.6, 5], size: [0.09, 0.16], rotation: [0, 360], angularVelocity: [-110, 110], heightOverLife: [[0, 1], [0.14, 0.15], [0.28, 1], [0.42, 0.2], [0.56, 0.9], [0.7, 0.12], [0.85, 1], [1, 0.3]],
    collision: { against: "depth", bounce: 0, friction: 0.9 }, colorOverLife: [[0, [1, 1, 1, 0]], [0.06, [1, 1, 1, 1]], [0.92, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]] } } },
] });
