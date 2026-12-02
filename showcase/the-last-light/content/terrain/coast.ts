import { file, ref } from '@origingame/engine/author';
import { coastHeights } from '../../lib/ground.ts';
import { PATH, SAMPLES, SIZE } from '../../lib/layout.ts';

// The coast: its macro shape from lib/ground.ts, then the generator lays
// the path into the turf and paints the layers by the ground: rock where
// it is too steep for turf, wave-washed rock along the waterline.

const heights = coastHeights();

export default file.terrain({
  source: { kind: 'heightfield', field: { columns: SAMPLES, rows: SAMPLES, heights } },
  generate: {
    size: { x: SIZE, y: SIZE }, columns: SAMPLES, rows: SAMPLES, seed: 3, sea: 0,
    stages: [
      // The path, trodden a hand's breadth into the turf, its bare earth
      // (layer 2) out to its edges.
      { kind: 'roads', paths: [PATH.map(([x, z]) => ({ x, y: z }))], smooth: 0,
        section: { parts: [{ name: "path", width: 0.6, layer: 2 }], clearance: 0.09, reach: 0.6, round: 0.4, raise: false } },
      { kind: 'materials', breakup: { wavelength: 10 }, rules: [
        // Turf wherever it holds; rock where it is too steep or low.
        { layer: 0, bands: [{ input: 'height', min: 4, fade: 1.2, breakup: 0.6 }, { input: 'slope', max: 31, fade: 6, breakup: 4 }] },
        { layer: 1, bands: [{ input: 'slope', min: 33, max: 90, fade: 6, breakup: 4 }] },
        { layer: 1, bands: [{ input: 'height', min: 1, max: 3.5, fade: 1, breakup: 0.6 }] },
        // Wave-washed rock and the seabed.
        { layer: 3, bands: [{ input: 'height', max: 1, fade: 0.8, breakup: 0.3 }] },
      ] },
    ],
  },
  heightBlend: 0.5,
  layers: [
    // Turf.
    {
      albedo: ref('base/terrain/textures/aerial_grass_rock_diff_1k'),
      normal: ref('base/terrain/textures/aerial_grass_rock_nor_gl_1k'),
      color: [0.62, 0.74, 0.5], roughness: 0.95, tile: 7,
      antiTiling: 0.7, macroTint: 0.6, macroRelief: 0.6,
    },
    // Cliff rock projected over steep faces.
    {
      albedo: ref('base/terrain/textures/rock_face_03_grey_1k'),
      normal: ref('base/terrain/textures/rock_face_03_nor_gl_1k'),
      color: [0.78, 0.78, 0.8], roughness: 0.9, tile: 14,
      antiTiling: 0.5, normalStrength: 1.6, triplanar: true, macroTint: 0.5, macroRelief: 0.5,
    },
    // The trodden path.
    {
      albedo: ref('base/terrain/textures/forest_ground_04_diff_1k'),
      normal: ref('base/terrain/textures/forest_ground_04_nor_gl_1k'),
      color: [0.95, 0.8, 0.66], roughness: 1, tile: 2.5,
      antiTiling: 0.6, macroTint: 0.3, macroRelief: 0.3,
    },
    // Wave-washed rock and seabed.
    {
      albedo: ref('base/terrain/textures/rock_face_03_grey_1k'),
      normal: ref('base/terrain/textures/rock_face_03_nor_gl_1k'),
      color: [0.3, 0.31, 0.33], roughness: 0.45, tile: 14, triplanar: true,
    },
  ],
});
