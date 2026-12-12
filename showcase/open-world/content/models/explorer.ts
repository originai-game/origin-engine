import { file } from "@origingame/engine/author";

// The cloak is cloth. Its nominally black JPEG emission map contains compression noise.
export default file.import({ kind: "model", source: "assets/models/explorer.glb", pivot: "bottom", height: 1.75, importEmissive: false, relaxSkin: true, streamTextures: true });
