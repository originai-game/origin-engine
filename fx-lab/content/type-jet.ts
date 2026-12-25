import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// An engine's exhaust down -Y: a thin flame, the shock diamonds in it, the air it bends.
const flame = { kind: "ring", ring: { inner: 0.42, height: [0, 1], colors: [[1, 1, 1, 0], [1, 1, 1, 0.9], [1, 1, 1, 0]] } } as const;
export default file.vfx({ duration: 1, looping: true, elements: [
  { life: 1, offset: [0, 2.2, 0], rotate: [90, 0, 0], node: { kind: "mesh", shape: flame, size: [0.26, 0.26, 1.9], effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.1, 0.24, 1.1, 1], fresnel: { power: 1.6, invert: true }, erosion: 0.4, erosionSoftness: 0.5, noise: { uv: { tile: [5, 1], scroll: [0, 5] } } } } },
  { life: 1, offset: [0, 2.2, 0], rotate: [90, 0, 0], node: { kind: "mesh", shape: flame, size: [0.13, 0.13, 1.5], effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.35, 0.5, 1.3, 1], fresnel: { power: 1.2, invert: true }, noise: { uv: { tile: [3, 1], scroll: [0, 7] } }, erosion: 0.25, erosionSoftness: 0.6 } } },
  ...[0.3, 0.6, 0.88, 1.13].map((d, i) => ({ life: 1, offset: [0, 2.2 - d, 0] as [number, number, number], node: { kind: "mesh" as const, shape: { kind: "sphere" as const }, size: [0.12 - i * 0.02, 0.24 - i * 0.03, 0.12 - i * 0.02] as [number, number, number], effect: { look: { kind: "emissive" as const }, color: [3.4 - i * 0.6, 2.6 - i * 0.4, 3.6 - i * 0.4, 1] as [number, number, number, number], fresnel: { power: 3, invert: true } } } })),
  { life: 1, offset: [0, 1.2, 0], rotate: [90, 0, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.7, height: [0, 1] } }, size: [0.6, 0.6, 1.8], effect: { look: { kind: "distortion", strength: 0.03 }, doubleSided: true, fresnel: { power: 1.5, invert: true }, noise: { uv: { tile: [4, 2], scroll: [0, 4] } }, erosion: 0.3, erosionSoftness: 0.6 } } },
  { life: 1, offset: [0, 0.6, 0], node: { kind: "light", color: [0.45, 0.6, 1], distance: 5, intensity: curve([0, 5], [0.3, 5.6], [0.5, 4.8], [0.8, 5.4], [1, 5]) } },
] });
