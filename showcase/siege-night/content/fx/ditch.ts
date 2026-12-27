import { file, ref } from "@origingame/engine/author";

// Three metres of the ditch (along X) lying dark: pitch between its trodden banks.
export default file.vfx({
  duration: 60, looping: true,
  elements: [
    { life: 60, node: { kind: "decal", texture: ref("base/textures/splash"), size: [5.2, 1.6, 3], color: [0.006, 0.005, 0.004, 0.98], roughness: 0.1, wet: true } },
  ],
});
