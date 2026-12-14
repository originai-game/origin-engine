import { file } from "@origingame/engine/author";

export default file.import({
  kind: "model", source: "assets/models/explorer.glb", pivot: "bottom", height: 1.75,
  // UV islands split the cloak's shading. Its black JPEG emission contains compression noise.
  smoothNormals: true, importEmissive: false, relaxSkin: true, streamTextures: true,
});
