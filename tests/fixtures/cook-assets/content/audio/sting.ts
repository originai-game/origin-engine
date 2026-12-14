import { file } from "@origingame/engine/author";

// The intro timeline loops this jingle under the drop.
export default file.sfx({ layers: [{ freq: 523.25, sustain: 0.08, decay: 0.05, duty: 0.3, gain: 0.25 }, { freq: 659.25, sustain: 0.08, decay: 0.05, duty: 0.3, delay: 0.12, gain: 0.25 }, { freq: 783.99, sustain: 0.2, decay: 0.3, duty: 0.3, vibDepth: 0.01, vibRate: 6, delay: 0.24, gain: 0.3 }], seed: 0, pitch: 1, length: 1, volume: 1 });
