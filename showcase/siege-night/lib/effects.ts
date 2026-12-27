// The night's fire, dust and sparks, which every effect of the siege is made
// of: a flame is the simulated tongue (content/textures/flame.ts), dust and
// smoke the simulated billow, each sized and paced by who uses it.
import { ref } from "@origingame/engine/author";

export const curve = (...keys: [number, number][]) => ({ kind: "curve" as const, keys });
type Range = [number, number];
type Shape = { kind: "sphere"; radius: number } | { kind: "ring"; radius: number; inner?: number } | { kind: "box"; halfExtents: [number, number, number] } | { kind: "cone"; angleDegrees: number; radius: number };
/** `burst` at once, or `rate` a second for as long as the element lasts. */
type Flow = { burst: number } | { rate: number; prewarm?: boolean };
const flow = (f: Flow, life: number) => "burst" in f
  ? { looping: false, duration: 0.1, rate: 0, bursts: [{ time: 0, count: f.burst }], maxParticles: f.burst }
  : { looping: true, duration: 1, rate: f.rate, prewarm: f.prewarm ?? false, maxParticles: Math.ceil(f.rate * life * 1.15) + 2 };

const SHEET = { columns: 8, rows: 6, blend: true, mode: { kind: "life" as const } };

/** Tongues of flame, `size` metres tall, that stand on where they are born. */
export function flames(f: Flow, shape: Shape, size: Range, o: { life?: Range; heat?: number; speed?: Range; spread?: number; rise?: number } = {}) {
  const life = o.life ?? [0.55, 0.95], h = o.heat ?? 1;
  return { kind: "emitter" as const, asset: {
    ...flow(f, life[1]), look: { kind: "emissive" as const, opacity: 0.25 }, shape, speed: o.speed ?? [0.2, 0.9] as Range, spread: o.spread ?? 12, gravity: [0, o.rise ?? 1.2, 0] as [number, number, number], drag: 0.8, wind: 0.25,
    lifetime: life, size, sizeOverLife: [[0, 0.55], [0.25, 1], [1, 1.15]] as Range[], pivot: [0, -0.32] as Range, align: { kind: "upright" as const, axis: [0, 1, 0] as [number, number, number] }, rotation: [-9, 9] as Range,
    texture: ref("base/textures/flame#emission"), sheet: SHEET, softDistance: 0.35, color: [62 * h, 40 * h, 24 * h, 1] as [number, number, number, number],
    colorOverLife: [[0, [1, 1, 1, 0]], [0.08, [1, 1, 1, 1]], [0.6, [0.9, 0.7, 0.55, 1]], [1, [0.3, 0.12, 0.05, 0]]] as [number, [number, number, number, number]][],
  } };
}

/** Billows of dust or smoke of `grey`, as thick as `alpha`. */
export function billows(f: Flow, shape: Shape, size: Range, o: { life?: Range; grey?: readonly [number, number, number]; alpha?: number; speed?: Range; spread?: number; rise?: number; drag?: number; grow?: number } = {}) {
  const life = o.life ?? [1.4, 2.8], a = o.alpha ?? 0.5, [r, g, b] = o.grey ?? [0.42, 0.37, 0.31];
  return { kind: "emitter" as const, asset: {
    ...flow(f, life[1]), look: { kind: "medium" as const }, shape, speed: o.speed ?? [1.5, 4.5] as Range, spread: o.spread ?? 40, gravity: [0, o.rise ?? 0.05, 0] as [number, number, number], drag: o.drag ?? 2.2, wind: 0.5,
    lifetime: life, size, sizeOverLife: [[0, 0.4], [0.2, 1], [1, o.grow ?? 2]] as Range[], rotation: [0, 360] as Range, angularVelocity: [-16, 16] as Range,
    texture: ref("base/textures/billow"), sheet: { ...SHEET, rows: 8 }, softDistance: 0.9, color: [r, g, b, 1] as [number, number, number, number],
    colorOverLife: [[0, [1, 1, 1, 0]], [0.06, [1, 1, 1, a]], [0.4, [0.95, 0.95, 0.95, a * 0.6]], [1, [0.9, 0.9, 0.9, 0]]] as [number, [number, number, number, number]][],
  } };
}

/** Hot specks flung out and falling, or, with a `rise`, carried up on the heat. */
export function sparks(f: Flow, shape: Shape, speed: Range, o: { life?: Range; size?: Range; spread?: number; rise?: number; heat?: number } = {}) {
  const life = o.life ?? [0.4, 1.3], h = o.heat ?? 1, up = o.rise !== undefined;
  return { kind: "emitter" as const, asset: {
    ...flow(f, life[1]), look: { kind: "emissive" as const }, shape, speed, spread: o.spread ?? 60, gravity: [0, o.rise ?? -9.8, 0] as [number, number, number], drag: up ? 0.6 : 0.9, wind: 0.6,
    lifetime: life, size: o.size ?? [0.018, 0.055] as Range, align: { kind: "velocity" as const, stretch: up ? 0.02 : 0.035 }, noise: { strength: up ? 3.5 : 1, frequency: 0.7 },
    color: [9 * h, 2.9 * h, 0.5 * h, 1] as [number, number, number, number], colorOverLife: [[0, [1, 1, 1, 1]], [0.5, [0.7, 0.5, 0.4, 1]], [1, [0.2, 0.06, 0.03, 0]]] as [number, [number, number, number, number]][],
  } };
}

/** Dry grass torn up and blown along. */
export function chaff(f: Flow, shape: Shape, speed: Range) {
  const life: Range = [0.5, 1.2];
  return { kind: "emitter" as const, asset: {
    ...flow(f, life[1]), look: { kind: "medium" as const }, shape, speed, spread: 30, gravity: [0, -5, 0] as [number, number, number], drag: 1.6, wind: 0.6,
    lifetime: life, size: [0.03, 0.07] as Range, align: { kind: "velocity" as const, stretch: 0.03 }, noise: { strength: 3, frequency: 0.8 },
    color: [0.42, 0.33, 0.13, 1] as [number, number, number, number], colorOverLife: [[0, [1, 1, 1, 1]], [0.7, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][],
  } };
}

/** The light a fire throws, flickering, over a looping element. */
export const flicker = (intensity: number, distance: number, color: [number, number, number] = [1, 0.45, 0.14]) =>
  ({ kind: "light" as const, color, distance, intensity: curve([0, intensity], [0.17, intensity * 0.72], [0.31, intensity * 1.12], [0.5, intensity * 0.82], [0.66, intensity * 1.05], [0.83, intensity * 0.78], [1, intensity]) });
/** What fire and stone leave on the ground, `across` metres. */
export const char = (across: number, fade: number) =>
  ({ kind: "decal" as const, texture: ref("base/textures/char"), size: [across, 1.8, across] as [number, number, number], turn: [0, 360] as Range, roughness: 0.96, fade });

export const LOW: [number, number, number] = [-90, 0, 0];
