import { file, ref } from "@origingame/engine/author";

// Leaves drifting down past the ruins, looping.
export default file.vfx({
  duration: 3,
  looping: true,
  elements: [
    { at: 0, life: 3, node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/falling-leaves"), size: 8 } },
  ],
});
