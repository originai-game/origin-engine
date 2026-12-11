import { file } from "@origingame/engine/author";

// A boot on bare rock: a hard heel knock, the sole's slap and grit turning under it.
export default file.sfx({
  variants: 6,
  spread: 1.4,
  volume: 0.8,
  layers: [
    { wave: "noise", highpass: 500, lowpass: 2600, q: 1.4, attack: 0.001, sustain: 0.004, decay: 0.03, punch: 1, gain: 0.9 },
    { wave: "noise", highpass: 1800, lowpass: 5000, q: 0.7, delay: 0.02, attack: 0.004, decay: 0.06, gain: 0.3 },
    { wave: "sine", freq: 310, freqEnd: 170, attack: 0.001, decay: 0.03, gain: 0.16 },
  ],
});
