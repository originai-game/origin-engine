import { file } from "@origingame/engine/author";

// A boot on loose sand and shingle: a slow crunch as it sinks, and the grains it throws.
export default file.sfx({
  variants: 6,
  spread: 1.6,
  volume: 0.8,
  layers: [
    { wave: "noise", highpass: 200, lowpass: 1300, q: 0.7, attack: 0.008, sustain: 0.02, decay: 0.14, gain: 1 },
    { wave: "noise", highpass: 500, lowpass: 2200, q: 0.7, delay: 0.06, attack: 0.012, decay: 0.11, gain: 0.45 },
    { wave: "sine", freq: 70, freqEnd: 48, attack: 0.004, decay: 0.06, gain: 0.12 },
  ],
});
