import { file, ref } from "@origingame/engine/author";

// The cold ring at the captain's feet: where he is, in any crowd.
const noise = ref("base/textures/noise");

export default file.vfx({
  duration: 4, looping: true,
  elements: [
    { at: 0, life: 0, offset: [0, 0.07, 0], rotate: [-90, 0, 0], node: {
      kind: "mesh", shape: { kind: "ring" }, scale: 0.95,
      effect: {
        look: { kind: "emissive" }, doubleSided: true, softDepth: 0, intensity: 1,
        main: { texture: noise, channel: "red", uv: { tile: [2, 0.2], scroll: [0.12, 0] } },
        ramp: [[0, [0.25, 0.5, 1, 0.35]], [1, [0.5, 0.9, 1.7, 0.75]]],
      },
    } },
  ],
});
