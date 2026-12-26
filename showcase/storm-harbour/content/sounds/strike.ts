import { file } from "@origingame/engine/author";

// The hull strikes something hard.
export default file.sfx({ layers: [
  { wave: "sine", freq: 95, freqEnd: 38, attack: 0.002, sustain: 0.05, decay: 0.4, gain: 0.7, drive: 0.4 },
  { wave: "noise", lowpass: 900, attack: 0.001, sustain: 0.03, decay: 0.18, gain: 0.4 },
], seed: 2, variants: 3 });
