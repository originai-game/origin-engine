import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// A scanner's sweep: a front that runs out over the ground, lines behind it, and a sheet that passes up through the place.
export default file.vfx({ duration: 1.8, elements: [
  { life: 1.3, offset: [0, 0.04, 0], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.8, colors: [[1, 1, 1, 1], [1, 1, 1, 0.3], [1, 1, 1, 0]] } }, scale: curve([0, 0.2], [1, 4.6]), effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.15, 2.4, 1.6, 1], alpha: curve([0, 1], [0.7, 0.8], [1, 0]) } } },
  ...[0.12, 0.24, 0.36].map((at) => ({ at, life: 1.2, offset: [0, 0.035, 0] as [number, number, number], rotate: [-90, 0, 0] as [number, number, number], node: { kind: "mesh" as const, shape: { kind: "ring" as const, ring: { inner: 0.985 } }, scale: curve([0, 0.2], [1, 4.2]), effect: { look: { kind: "emissive" as const }, doubleSided: true, color: [0.1, 1.2, 0.8, 1] as [number, number, number, number], alpha: curve([0, 0.8], [1, 0]) } } })),
  { life: 1.6, velocity: [0, 1.25, 0], node: { kind: "mesh", shape: { kind: "cylinder" }, size: [1.5, 0.12, 1.5], effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.2, 3, 2, 1], softDepth: 0.15, fresnel: { power: 1 }, alpha: curve([0, 0], [0.1, 0.9], [0.8, 0.7], [1, 0]) } } },
  { life: 1.6, velocity: [0, 1.25, 0], node: { kind: "light", color: [0.2, 1, 0.7], distance: 3.5, intensity: curve([0, 0], [0.1, 4], [0.8, 3], [1, 0]) } },
] });
