import { file } from "@origingame/engine/author";

// The radio opens: a click and a breath of hiss.
export default file.sfx({ layers: [
  { wave: "square", freq: 1250, sustain: 0.05, decay: 0.03, gain: 0.08 },
  { wave: "noise", highpass: 1800, lowpass: 5200, delay: 0.04, attack: 0.01, sustain: 0.12, decay: 0.12, gain: 0.1 },
], seed: 3 });
