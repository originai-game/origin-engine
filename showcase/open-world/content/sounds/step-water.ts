import { file } from "@origingame/engine/author";

// A hollow slap, then the finer spray falling back.
export default file.sfx({
  variants: 6,
  spread: 1.6,
  volume: 0.8,
  layers: [
    { wave: "noise", highpass: 180, lowpass: 1100, q: 1.5, attack: 0.002, decay: 0.09, gain: 1 },
    { wave: "sine", freq: 135, freqEnd: 290, attack: 0.004, decay: 0.045, gain: 0.18 },
    { wave: "noise", highpass: 1500, lowpass: 6300, q: 0.7, delay: 0.025, attack: 0.015, decay: 0.19, gain: 0.55 },
  ],
});
