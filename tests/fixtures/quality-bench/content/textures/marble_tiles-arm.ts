import { file } from "@origingame/engine/author";

// Packed AO (r), roughness (g), metalness (b), as glTF reads them.
export default file.import({ kind: "texture", source: "assets/textures/marble_tiles/marble_tiles_arm_2k.jpg", usage: "linear" });
