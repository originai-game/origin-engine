import { file } from "@origingame/engine/author";

// Origin Agent's ice-276 (2.76 m wheelbase), metres with its wheels on y = 0. Its lamps are
// authored for daylight: the night keeps a seventh of a thousandth of them.
export default file.import({
  kind: "model",
  source: "assets/models/arctic-rover.glb",
  streamTextures: true,
  lods: [1, 0.5, 0.2],
  emissiveScale: { lamp: 0.00007, amber: 0.0001, red: 0.0003 },
});
