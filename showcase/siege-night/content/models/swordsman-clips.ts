import { file } from "@origingame/engine/author";

// Only this model's clips are used: the siege's own bodies play them retargeted.
export default file.import({ kind: "model", source: "assets/characters/swordsman-clips.glb", animation: { compress: true } });
