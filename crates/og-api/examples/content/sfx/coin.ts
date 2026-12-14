import { file } from "@origingame/engine/author";

// A synthesised pickup sound: a two-note chime, seeded, a little higher and shorter.
export default file.sfx({ layers: [{ freq: 988, arpAt: 0.06, arp: 1.335, sustain: 0.05, decay: 0.22, punch: 0.4, duty: 0.25, gain: 0.35 }], seed: 3, pitch: 1.1, length: 0.8, volume: 0.8 });
