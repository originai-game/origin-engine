import { file } from "@origingame/engine/author";

// Someone is aboard: two soft notes up.
export default file.sfx({ layers: [
  { wave: "sine", freq: 523, attack: 0.01, sustain: 0.12, decay: 0.5, gain: 0.3 },
  { wave: "sine", freq: 784, delay: 0.16, attack: 0.01, sustain: 0.14, decay: 0.8, gain: 0.3 },
], seed: 1 });
