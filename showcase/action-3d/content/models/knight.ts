import { file, ref } from "@origingame/engine/author";

// The knight: a 24-joint skin with its sword clips. The markers are
// footfalls (where each foot is lowest), which the game turns into steps.
// Armour, cloth and skin are separate materials over one atlas: a 2K base
// colour (the hero the camera comes close to), 1K normal and 512 metal-roughness.
export default file.import({
  kind: "model",
  source: "assets/characters/knight.glb",
  relaxSkin: true,
  streamTextures: true,
  // A far level of a few hundred triangles: what the courtyard's far side draws, and the physics stand-in while the character streams.
  lods: [1, 0.5, 0.25, 0.04],
  animation: {
    compress: true,
    // The signs' gestures come from the engine's humanoid library, retargeted onto this skeleton.
    libraries: [ref("base/anim/quaternius-ual/ual1-in-place")],
    events: [
      { clip: "Walk_Fight_Forward", marker: "step", time: 0.85 },
      { clip: "Walk_Fight_Forward", marker: "step", time: 1.68 },
      { clip: "Run_02", marker: "step", time: 0.03 },
      { clip: "Run_02", marker: "step", time: 0.41 },
    ],
  },
});
