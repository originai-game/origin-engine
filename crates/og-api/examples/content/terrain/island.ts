import { file } from "@origingame/engine/author";

// A generated island: noise under an island mask, eroded by water and
// slope, a sea level and shore band, lakes and rivers where the drainage
// gathers (channels carved with banks), and three layers placed by slope
// and the distance to water, the edges broken up by noise (grass on the
// flats, rock on the cliffs, wet earth along the banks, which keeps the
// marks of what crosses it), with two edit layers of hand edits laid over it.
export default file.terrain({
  generate: {
    size: { x: 256, y: 256 }, columns: 129, rows: 129, seed: 11, sea: 0,
    noise: {
      minHeight: -12, maxHeight: 40, octaves: 5, frequency: 2, gain: 0.5, warp: 0.1,
      mask: { kind: "island", falloff: 0.6 },
    },
    stages: [
      { kind: "erosion", steps: 60 },
      { kind: "thermal", talus: 35, iterations: 8 },
      { kind: "shore", width: 6 },
      { kind: "clamp", minHeight: -12, maxHeight: 40 },
      // Hand edits in metres about the island's centre, so they hold when
      // the seed or the stages above change: a level camp at the ground's
      // own height with its edge smoothed, before the water drains over it.
      {
        kind: "edit",
        mask: { minHeight: 1 },
        edits: [
          { kind: "flatten", area: { kind: "circle", centre: { x: -20, y: 10 }, radius: 9 }, falloff: 8 },
          { kind: "smooth", area: { kind: "circle", centre: { x: -20, y: 10 }, radius: 17 }, radius: 3, strength: 0.6 },
        ],
      },
      { kind: "water", source: 4000, width: 2, bank: 2 },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", max: 36, fade: 4, breakup: 4 }] },
        { layer: 1, bands: [{ input: "slope", min: 36, max: 90, fade: 4, breakup: 4 }] },
        { layer: 2, bands: [{ input: "water", max: 2, fade: 2, breakup: 1 }, { input: "slope", max: 35, fade: 4 }] },
      ] },
      // A rock trail painted from the camp down to the shore, over the
      // materials' layers.
      {
        kind: "edit",
        edits: [
          {
            kind: "paint", layer: 1, falloff: 1.5,
            area: { kind: "path", points: [{ x: -20, y: 10 }, { x: -45, y: 40 }, { x: -70, y: 85 }], width: 2.5 },
          },
        ],
      },
    ],
  },
  layers: [
    { color: [0.08, 0.12, 0.045], roughness: 0.95 },
    { color: [0.2, 0.19, 0.17], roughness: 0.9, triplanar: true },
    { color: [0.07, 0.055, 0.04], roughness: 0.55, ground: "mud" },
  ],
});
