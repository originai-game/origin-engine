import { file } from "@origingame/engine/author";

// One piece of masonry landing: a hard clack, the block's knock and grit skittering off it.
// Eight takes for the og.SoundScatter of a break: no two pieces of rubble land alike.
export default file.sfx({
  variants: 8,
  spread: 2.2,
  volume: 0.8,
  layers: [
    { wave: "noise", highpass: 400, lowpass: 2800, q: 1.6, attack: 0.001, sustain: 0.003, decay: 0.05, punch: 1, gain: 0.9 },
    { wave: "sine", freq: 220, freqEnd: 140, attack: 0.001, decay: 0.06, gain: 0.25 },
    { wave: "noise", highpass: 1500, lowpass: 5000, q: 0.7, delay: 0.03, attack: 0.004, decay: 0.09, gain: 0.25 },
  ],
});
