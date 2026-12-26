import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

const ball = { kind: "mesh", shape: { kind: "sphere" }, effect: {} } as const;

// `sustain` only: 0.3 to 1.1 s repeats for as long as the button is held. The game spawns it
// and lets go with `world.set(e, og.Vfx, { stopTick: world.tick })`, which plays the rest.
export default file.vfx({
  duration: 1.5,
  sustain: [0.3, 1.1],
  elements: [
    // Comes in before the part that repeats.
    { at: 0, life: 0.3, node: { ...ball, scale: curve([0, 0], [1, 1]) } },
    // Ends as it began, so the seam does not show. A `glow` would: it fades out over its life.
    { at: 0.3, life: 0.8, node: { ...ball, scale: curve([0, 1], [0.5, 1.3], [1, 1]) } },
    // An emitter that spans it runs on.
    { at: 0, until: 1.1, offset: [0, 1, 0], node: { kind: "emitter", asset: { rate: 20, maxParticles: 20, lifetime: [0.4, 0.8], size: [0.02, 0.05], speed: [0.5, 1] } } },
    // Once the game lets go.
    { at: 1.1, life: 0.4, node: { ...ball, scale: curve([0, 1], [1, 0]) } },
  ],
});
