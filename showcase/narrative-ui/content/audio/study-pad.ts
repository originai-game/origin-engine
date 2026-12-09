import { file } from "@origingame/engine/author";

// The study's ambient score: a slow minor pad that loops under every segment.
export default file.sfx({
  seed: 2,
  volume: 0.4,
  layers: [
    { wave: "sine", freq: 110, attack: 1.5, sustain: 6, release: 1.5, vibRate: 0.2, vibDepth: 0.01, gain: 0.5 },
    { wave: "sine", freq: 130.81, attack: 2, sustain: 5.5, release: 1.5, gain: 0.35 },
    { wave: "triangle", freq: 164.81, attack: 2.5, sustain: 5, release: 1.5, lowpass: 1200, gain: 0.25 },
    { wave: "sine", freq: 329.63, delay: 3, attack: 1, sustain: 2.5, release: 1.5, gain: 0.12 },
  ],
});
