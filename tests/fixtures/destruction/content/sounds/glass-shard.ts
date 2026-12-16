import { file } from "@origingame/engine/author";

// One shard of the ward-glass on the flagstones: a bright ring of three partials after a hard tick.
// Eight takes spread wide, as shards of different sizes ring at different pitches.
export default file.sfx({
  variants: 8,
  spread: 2.5,
  volume: 0.7,
  layers: [
    { wave: "noise", highpass: 4000, lowpass: 9000, q: 0.7, attack: 0.001, decay: 0.03, punch: 1, gain: 0.5 },
    { wave: "sine", freq: 3100, attack: 0.001, decay: 0.18, gain: 0.3 },
    { wave: "sine", freq: 4700, attack: 0.001, decay: 0.12, gain: 0.2 },
    { wave: "triangle", freq: 6200, attack: 0.001, decay: 0.08, gain: 0.12 },
  ],
});
