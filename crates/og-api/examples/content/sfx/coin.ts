import { file } from "@origingame/engine/author";

// A synthesised pickup sound: the coin preset, seeded, a little higher and shorter.
export default file.sfx({ preset: "coin", seed: 3, pitch: 1.1, length: 0.8, volume: 0.8 });
