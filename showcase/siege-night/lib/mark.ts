import { ref } from "@origingame/engine/author";

/**
 * Where a blow will land, `radius` metres round: a thin ring and cracks laid on
 * the ground itself, and a hair of light that closes on the middle as the
 * `seconds` run out.
 */
export function mark(radius: number, seconds: number, [r, g, b]: readonly [number, number, number]) {
  const size = (2 * radius) / 0.94;
  return {
    duration: seconds,
    elements: [
      { at: 0, life: seconds, node: { kind: "decal" as const, texture: ref("base/textures/mark"), size: [size, 3, size] as [number, number, number], turn: [0, 360] as [number, number], color: [r * 0.1, g * 0.1, b * 0.1, 1] as [number, number, number, number], emissive: [r, g, b] as [number, number, number], fade: 0.15 } },
      { at: 0, life: seconds, offset: [0, 0.1, 0] as [number, number, number], rotate: [-90, 0, 0] as [number, number, number], node: {
        kind: "mesh" as const, shape: { kind: "ring" as const, ring: { inner: 0.965, segments: 96 } },
        scale: { kind: "curve" as const, keys: [[0, radius], [1, 0.3]] as [number, number][] },
        effect: { look: { kind: "emissive" as const }, doubleSided: true, softDepth: 0, color: [r * 1.4, g * 1.4, b * 1.4, 1] as [number, number, number, number] },
      } },
    ],
  };
}
