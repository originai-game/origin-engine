import { file, ref } from "@origingame/engine/author";

// Igni, the sign of fire: a cone of flame from the caster's hand along the
// effect's +Z. Flame, a white core and bouncing sparks; soot and boiling air
// behind them; the light it throws and the kick of its release.
const forward = { rotate: [90, 0, 0] as const };
export default file.vfx({
  duration: 3,
  looping: false,
  events: [{ name: "burn", time: 0.12 }],
  params: [],
  elements: [
    { at: 0, node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/whoosh"), volume: 1, pitch: [0.72, 0.8] } },
    { at: 0.02, node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/swell"), volume: 0.8, pitch: [1.3, 1.4] } },
    { at: 0, node: { kind: "shake", trauma: 0.35 } },
    { at: 0, life: 0, ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/igni-heat") } },
    { at: 0, life: 0, ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/igni-smoke") } },
    { at: 0, life: 0, ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/igni-flame") } },
    { at: 0, life: 0, ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/igni-core") } },
    { at: 0, life: 0, ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/igni-embers") } },
    {
      at: 0,
      life: 0.22,
      node: { kind: "glow", color: [3.4, 2.2, 0.9, 0.85], size: { kind: "curve", keys: [[0, 0.15], [0.3, 0.9], [1, 0]] } },
    },
    {
      at: 0,
      life: 1.35,
      offset: [0, 0.3, 2.4],
      node: { kind: "light", color: [1, 0.5, 0.16], distance: 14, intensity: { kind: "curve", keys: [[0, 0], [0.08, 46], [0.75, 36], [1, 0]] } },
    },
  ],
});
