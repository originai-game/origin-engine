import { file, ref } from "@origingame/engine/author";
import { MOUNTAINS, WIND } from "../../lib/route.ts";
import { STAGE } from "../../lib/stage.ts";

/** Up the valley from the line where the stage reaches snow. */
const HEAD = [[-2300, STAGE.snow - 60], [2000, STAGE.snow - 60], [2000, -3000], [-2300, -3000]].map(([x, z]) => ({ x: x! - MOUNTAINS.at.x, y: z! - MOUNTAINS.at.z }));
const TUSSOCK = 0, ROCK = 1, SCREE = 2, BUSH = 3, SNOW = 4;

// The Southern Alps round the Hooker valley as they stand, Aoraki at their
// head: bush on the lower walls, tussock and scree over it, snow on the tops
// and down the gullies that hold it. Drawn only: nobody drives there.
export default file.terrain({
  collision: false,
  source: { kind: "image", source: "assets/terrain/mountains.png", height: [449, 3731] },
  generate: {
    size: MOUNTAINS.size, columns: 1281, rows: 1601, seed: 9,
    stages: [
      // The snow the stage ends on runs on up the valley's head and the feet of its walls, in patches along its edge.
      {
        kind: "edit",
        mask: { areas: [{ kind: "polygon", points: HEAD }], falloff: 40, breakup: { reach: 900, wavelength: 190, octaves: 6, stretch: 1.6, azimuth: WIND, seed: 3 }, maxHeight: 900, heightFade: 260, maxSlope: 28, slopeFade: 17 },
        edits: [{ kind: "paint", layer: SNOW, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 20000 } }],
      },
      // The wind has stripped the steepest sides of the moraine there to its stones.
      {
        kind: "edit",
        mask: { areas: [{ kind: "polygon", points: HEAD }], breakup: { reach: 500, wavelength: 70, octaves: 6, stretch: 1.6, azimuth: WIND, seed: 6 }, maxHeight: 1000, heightFade: 100, minSlope: 30, slopeFade: 14 },
        edits: [{ kind: "paint", strength: 0.95, layer: SCREE, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 20000 } }],
      },
      // Down the foot of the walls the stones come through in tongues and islands, and the snow lies on among them.
      {
        kind: "edit",
        mask: { areas: [{ kind: "polygon", points: HEAD }], breakup: { reach: 4000, wavelength: 85, octaves: 6, stretch: 1.8, azimuth: WIND, seed: 21 }, maxHeight: 1050, heightFade: 100, minSlope: 19, slopeFade: 7 },
        edits: [{ kind: "paint", strength: 0.75, layer: SCREE, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 20000 } }],
      },
      // Snow has stayed in the lee of what stands there.
      {
        kind: "edit",
        mask: { areas: [{ kind: "polygon", points: HEAD }], breakup: { reach: 4000, wavelength: 60, octaves: 5, stretch: 2.2, azimuth: WIND, seed: 14 }, maxHeight: 1050, heightFade: 100 },
        edits: [{ kind: "paint", strength: 0.5, layer: SNOW, area: { kind: "circle", centre: { x: 0, y: 0 }, radius: 20000 } }],
      },
      {
        kind: "materials", convexity: 90, breakup: { wavelength: 420, octaves: 7 },
        rules: [
          { layer: TUSSOCK, bands: [{ input: "slope", max: 36, fade: 8, breakup: 8 }, { input: "height", max: 1500, fade: 250, breakup: 160 }] },
          { layer: SCREE, weight: 0.9, bands: [{ input: "slope", min: 27, max: 42, fade: 5, breakup: 8 }, { input: "height", min: 980, max: 2100, fade: 220, breakup: 160 }] },
          { layer: BUSH, weight: 2.2, bands: [{ input: "slope", min: 9, max: 47, fade: 4, breakup: 5 }, { input: "height", max: 1130, fade: 70, breakup: 170 }] },
          { layer: ROCK, weight: 1.5, bands: [{ input: "slope", min: 40, fade: 6, breakup: 7 }] },
          { layer: SNOW, weight: 5, bands: [{ input: "height", min: 1720, fade: 330, breakup: 260 }, { input: "slope", max: 45, fade: 6, breakup: 8 }] },
          { layer: SNOW, weight: 3, bands: [{ input: "height", min: 1350, fade: 260, breakup: 200 }, { input: "convexity", max: -3, fade: 4 }, { input: "slope", max: 50, fade: 6 }] },
        ],
      },
    ],
  },
  heightBlend: 0.3,
  layers: [
    { albedo: ref("base/ground/fell"), normal: ref("base/ground/fell-normal"), color: [1, 1, 0.85], roughness: 0.96, tile: 62, macroRelief: 0.6, macroTint: 0.6 },
    { albedo: ref("base/ground/rock"), normal: ref("base/ground/rock-normal"), color: [0.8, 0.82, 0.86], roughness: 0.88, tile: 70, triplanar: true, normalStrength: 1.6, macroRelief: 0.8, bedding: 18 },
    { albedo: ref("base/ground/moraine"), normal: ref("base/ground/moraine-normal"), color: [0.95, 0.96, 1], roughness: 0.94, tile: 64, normalStrength: 1.6, macroRelief: 0.7 },
    { albedo: ref("base/ground/crag"), normal: ref("base/ground/crag-normal"), color: [0.62, 0.7, 0.62], roughness: 0.95, tile: 80, macroRelief: 0.6, macroTint: 0.6 },
    { albedo: ref("base/ground/firn"), normal: ref("base/ground/firn-normal"), roughness: 0.7, tile: 42, antiTiling: 0, cover: 0.75, normalStrength: 1.8, macroRelief: 1, macroTint: 0.15 },
  ],
});
