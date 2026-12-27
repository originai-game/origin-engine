import { billows, curve, sparks } from "./effects.ts";

type Rgba = [number, number, number, number];

/**
 * Where a blow will land, `radius` metres round and `seconds` on: the ground
 * itself gives, cracks running out until they reach as far as the blow does,
 * with dust and hot grit shaken up out of them.
 */
export function cracking(radius: number, seconds: number, seed: number) {
  return {
    duration: seconds,
    elements: [
      { life: seconds, offset: [0, 0.05, 0] as [number, number, number], node: { kind: "mesh" as const, shape: { kind: "cracks" as const, seed, spread: 360, count: 11, length: [0.5, 1] as [number, number], width: 0.075, jag: 0.8 }, scale: curve([0, 0.2 * radius], [0.8, radius], [1, radius]), effect: { look: { kind: "multiply" as const }, color: [0.03, 0.025, 0.02, 1] as Rgba, alpha: curve([0, 0], [0.12, 1], [1, 1]) } } },
      { life: seconds, offset: [0, 0.1, 0] as [number, number, number], node: billows({ rate: 11 * radius }, { kind: "ring", radius, inner: 0.4 * radius }, [0.35, 0.8], { speed: [0.1, 0.5], spread: 70, alpha: 0.42, life: [0.4, 0.8], rise: 0.7, grow: 1.6 }) },
      { life: seconds, offset: [0, 0.05, 0] as [number, number, number], node: sparks({ rate: 9 * radius }, { kind: "ring", radius }, [0.6, 1.8], { spread: 80, life: [0.25, 0.6] }) },
    ],
  };
}

/** The light a burning stone throws under itself as it comes down, over its own shadow. */
export function looming(radius: number, seconds: number) {
  return {
    duration: seconds,
    elements: [
      { life: seconds, offset: [0, 0.06, 0] as [number, number, number], rotate: [-90, 0, 0] as [number, number, number], node: { kind: "mesh" as const, shape: { kind: "ring" as const, ring: { inner: 0, segments: 32, colors: [[1, 1, 1, 1], [1, 1, 1, 0.8], [1, 1, 1, 0]] as [Rgba, Rgba, Rgba] } }, scale: curve([0, radius], [1, 0.45 * radius]), effect: { look: { kind: "multiply" as const }, softDepth: 0, color: [0.1, 0.09, 0.08, 1] as Rgba, alpha: curve([0, 0], [0.5, 0.4], [1, 1]) } } },
      { life: seconds, offset: [0, 1.6, 0] as [number, number, number], node: { kind: "light" as const, color: [1, 0.46, 0.15] as [number, number, number], distance: 2.6 * radius, intensity: curve([0, 0], [0.5, 4], [1, 46]) } },
    ],
  };
}
