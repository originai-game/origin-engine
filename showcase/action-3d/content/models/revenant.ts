import { file } from "@origingame/engine/author";

// The revenant: the knight's skeleton with its own clips; the markers are footfalls.
export default file.import({
  kind: "model",
  source: "assets/characters/revenant.glb",
  streamTextures: true,
  // A far level of a few hundred triangles: what the courtyard's far side draws, and the physics stand-in while the character streams.
  lods: [1, 0.5, 0.25, 0.04],
  animation: {
    compress: true,
    events: [
      { clip: "Walk_Fight_Forward", marker: "step", time: 0.87 },
      { clip: "Walk_Fight_Forward", marker: "step", time: 1.68 },
    ],
  },
});
