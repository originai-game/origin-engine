import { file } from "@origingame/engine/author";

// Solen's murmured voice under a spoken line: a low, wavering hum.
export default file.sfx({
  seed: 7,
  volume: 0.55,
  layers: [
    { wave: "triangle", freq: 140, freqEnd: 118, attack: 0.04, sustain: 1.3, release: 0.3, vibRate: 5.5, vibDepth: 0.06, lowpass: 900, gain: 0.8 },
    { wave: "noise", attack: 0.02, sustain: 1.2, release: 0.3, lowpass: 600, gain: 0.08 },
  ],
});
