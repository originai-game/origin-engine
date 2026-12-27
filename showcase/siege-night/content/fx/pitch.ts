import { file } from "@origingame/engine/author";
import { ref } from "@origingame/engine/author";

// Pitch on the ground until it burns or is trodden in: black, and wet to the moon.
export default file.vfx({
  duration: 26,
  elements: [
    { life: 26, node: { kind: "decal", texture: ref("base/textures/splash"), size: [7.4, 1.6, 7.4], turn: [0, 360], color: [0.006, 0.005, 0.004, 0.97], roughness: 0.12, wet: true, fade: 2.5 } },
  ],
});
