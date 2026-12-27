import { file, ref } from "@origingame/engine/author";
import { MOUNTAINS } from "../../lib/route.ts";

const TUSSOCK = 0, ROCK = 1, SCREE = 2, BUSH = 3, SNOW = 4;

// The Southern Alps round the Hooker valley as they stand, Aoraki at their
// head: bush on the lower walls, tussock and scree over it, snow on the tops
// and down the gullies that hold it. Drawn only: nobody drives there.
export default file.terrain({
  collision: false,
  source: { kind: "image", source: "assets/terrain/mountains.png", height: [452, 3731] },
  generate: {
    size: MOUNTAINS.size, columns: 1281, rows: 1601, seed: 9,
    stages: [
      // The snow the stage ends on runs on up the valley's head.
      { kind: "edit", mask: { maxSlope: 36, slopeFade: 9 }, edits: [{ kind: "paint", layer: SNOW, falloff: 420, area: { kind: "circle", centre: { x: -150 - MOUNTAINS.at.x, y: -1290 - MOUNTAINS.at.z }, radius: 520 } }] },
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
    { color: [0.19, 0.165, 0.085], roughness: 0.96, tile: 40, macroRelief: 0.6, macroTint: 0.6 },
    { albedo: ref("base/ground/rock"), normal: ref("base/ground/rock-normal"), color: [0.8, 0.82, 0.86], roughness: 0.88, tile: 70, triplanar: true, normalStrength: 1.6, macroRelief: 0.8, bedding: 18 },
    { albedo: ref("base/ground/scree"), normal: ref("base/ground/scree-normal"), color: [0.85, 0.86, 0.88], roughness: 0.94, tile: 30, macroRelief: 0.6 },
    { color: [0.034, 0.05, 0.02], roughness: 0.95, tile: 24, macroRelief: 0.7, macroTint: 0.6 },
    { color: [0.82, 0.86, 0.92], roughness: 0.62, tile: 30, macroRelief: 0.5, macroTint: 0.15 },
  ],
});
