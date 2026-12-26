import { file, ref } from "@origingame/engine/author";

// Where the keep's trebuchets will come down.
const noise = ref("base/textures/noise");

export default file.vfx({
  duration: 2.2,
  elements: [
    { at: 0, life: 2.2, offset: [0, 0.12, 0], rotate: [-90, 0, 0], node: {
      kind: "mesh", shape: { kind: "ring" }, scale: { kind: "curve", keys: [[0, 7.5], [0.12, 5], [1, 5]] },
      effect: {
        look: { kind: "emissive" }, doubleSided: true, softDepth: 0, intensity: { kind: "curve", keys: [[0, 0], [0.1, 1], [0.92, 1.4], [1, 0]] },
        main: { texture: noise, channel: "red", uv: { tile: [2, 0.2], scroll: [0.3, 0] } },
        ramp: [[0, [0.80, 0.53, 0.17, 0.6]], [0.5, [1.6, 1.05, 0.35, 0.85]], [1, [2.40, 1.58, 0.52, 1]]],
      },
    } },
  ],
});
