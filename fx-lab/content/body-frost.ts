import { file, ref } from "@origingame/engine/author";

// Frozen: ice spreads over the body, then lets go.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, node: { kind: "body", lift: 0.006, color: [0.3, 0.55, 0.8, 0.9], look: { kind: "medium" },
    effect: { main: { texture: ref("base/cells"), channel: "red", uv: { tile: [3, 3] } }, noise: { texture: ref("base/cells"), channel: "red", uv: { tile: [2, 2] } }, erosion: { kind: "curve", keys: [[0, 1], [0.45, 0], [0.8, 0], [1, 1]] }, erosionSoftness: 0.15, erosionEdge: { width: 0.08, color: [1.6, 2.4, 3, 1] } } } },
  { life: 1.5, node: { kind: "body", lift: 0.01, color: [0.5, 1.2, 2.2, 1], effect: { fresnel: { power: 2.5 }, alpha: { kind: "curve", keys: [[0, 0], [0.45, 1], [0.8, 1], [1, 0]] } } } },
] });
