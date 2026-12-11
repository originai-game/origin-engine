import { file } from "@origingame/engine/author";

// A boot through grass: a soft blade rustle over a dull heel, and the blades springing back.
// Six takes, so no two steps in a row are the same recording.
export default file.sfx({
  variants: 6,
  spread: 1.6,
  volume: 0.8,
  layers: [
    { wave: "noise", highpass: 900, lowpass: 3200, q: 0.7, attack: 0.01, sustain: 0.012, decay: 0.1, gain: 0.9 },
    { wave: "noise", highpass: 1600, lowpass: 4500, q: 0.7, delay: 0.055, attack: 0.01, decay: 0.08, gain: 0.4 },
    { wave: "sine", freq: 92, freqEnd: 58, attack: 0.002, decay: 0.05, gain: 0.14 },
  ],
});
