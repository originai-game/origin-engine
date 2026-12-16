import { file } from "@origingame/engine/author";

// The revenant: the knight's skeleton with its own clips; the markers are footfalls.
// Armour, cloth and skin are opaque; the torn hems are "rags", alpha-tested and
// two-sided over a base colour of their own. Its maps are 1K (metal-roughness 512):
// three of them fight at arm's length, where 1K is past the screen's density.
export default file.import({
  kind: "model",
  source: "assets/characters/revenant.glb",
  streamTextures: true,
  // One sleeve triangle stretches when the left arm swings forward.
  relaxSkin: true,
  // A far level of a few hundred triangles: what the courtyard's far side draws, and the physics stand-in while the character streams.
  lods: [1, 0.5, 0.25, 0.04],
  animation: {
    compress: true,
    events: [
      { clip: "Walk_Fight_Forward_inplace", marker: "step", time: 0.87 },
      { clip: "Walk_Fight_Forward_inplace", marker: "step", time: 1.68 },
    ],
  },
});
