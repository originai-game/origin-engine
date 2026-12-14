import { file } from "@origingame/engine/author";

// A tiny UI tick, loaded as base/audio/click.
export default file.sfx({ layers: [{ wave: "triangle", freq: 1800, attack: 0.0005, sustain: 0, decay: 0.025, gain: 0.35 }], seed: 0, pitch: 1, length: 1, volume: 1 });
