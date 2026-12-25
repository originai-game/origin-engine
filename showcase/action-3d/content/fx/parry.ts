import { file, ref } from "@origingame/engine/author";

// Steel-on-steel parry clash: sharp velocity-stretched sparks, a tight
// white-gold flash and a brief warm light burst without a bloated halo, held
// for a moment.
export default file.vfx({
  duration: 0.75,
  looping: false,
  events: [],
  params: [],
  elements: [
    { at: 0, node: { kind: "sound", asset: ref("base/sounds/hit-armor"), volume: 1, pitch: [0.97, 1.03] } },
    {
      at: 0,
      life: 0,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "emitter",
        seed: 0,
        asset: ref("base/fx/sparks"),
      },
    },
    {
      at: 0,
      life: 0.1,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "glow",
        color: [2.6, 1.9, 0.9, 0.72],
        size: {
          kind: "curve",
          keys: [
            [0, 0.08],
            [0.25, 0.26],
            [1, 0],
          ],
        },
      },
    },
    {
      at: 0,
      life: 0.14,
      offset: [0, 0.1, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "light",
        color: [1, 0.78, 0.42],
        distance: 3.5,
        intensity: {
          kind: "curve",
          keys: [
            [0, 4.0],
            [0.35, 1.2],
            [1, 0],
          ],
        },
      },
    },
    {
      at: 0,
      life: 0,
      offset: [0, 0, 0],
      rotate: [0, 0, 0],
      velocity: [0, 0, 0],
      acceleration: [0, 0, 0],
      node: {
        kind: "shake",
        trauma: 0.57,
      },
    },
    { life: 0.1, node: { kind: "hit-stop" } },
  ],
});
