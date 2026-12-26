import { file, ref } from "@origingame/engine/author";

// Where a mangonel's stone will come down: get off it.
const noise = ref("base/textures/noise");

export default file.vfx({
  duration: 2.2,
  elements: [
    { at: 0, life: 2.2, offset: [0, 0.12, 0], rotate: [-90, 0, 0], node: {
      kind: "mesh", shape: { kind: "ring" }, scale: { kind: "curve", keys: [[0, 5.1], [0.12, 3.4], [1, 3.4]] },
      effect: {
        look: { kind: "emissive" }, doubleSided: true, softDepth: 0, intensity: { kind: "curve", keys: [[0, 0], [0.1, 1], [0.92, 1.4], [1, 0]] },
        main: { texture: noise, channel: "red", uv: { tile: [2, 0.2], scroll: [0.3, 0] } },
        ramp: [[0, [1.20, 0.11, 0.04, 0.6]], [0.5, [2.4, 0.22, 0.08, 0.85]], [1, [3.60, 0.33, 0.12, 1]]],
      },
    } },
  ],
});
