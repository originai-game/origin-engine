import { file } from "@origingame/engine/author";

// A dry sole tap followed by the hollow resonance of a sprung floor.
export default file.sfx({
  variants: 6,
  spread: 1.4,
  volume: 0.8,
  layers: [
    { wave: "noise", highpass: 450, lowpass: 3400, q: 1.2, attack: 0.001, sustain: 0.003, decay: 0.025, punch: 1, gain: 0.65 },
    { wave: "sine", freq: 158, freqEnd: 112, attack: 0.003, decay: 0.14, gain: 0.42 },
    { wave: "sine", freq: 381, freqEnd: 342, delay: 0.012, attack: 0.002, decay: 0.075, gain: 0.17 },
  ],
});
