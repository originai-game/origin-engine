import { file, ref } from "@origingame/engine/author";

// A 256 m valley: ridged hills worn by water into valleys and spurs,
// slumped where steep, a path routed up from the valley floor, the stream
// and pools its drainage makes, and its layers placed by the ground (gravel
// by the water and scree under the cliffs, rock on the steep, grass
// elsewhere).
export default file.terrain({
  generate: {
    size: { x: 256, y: 256 }, columns: 257, rows: 257, seed: 4, sea: 1,
    noise: { minHeight: -8, maxHeight: 44, octaves: 5, frequency: 1.1, gain: 0.42, warp: 0.2, mask: { kind: "ridge", strength: 0.3 } },
    stages: [
      { kind: "erosion", steps: 120, erosion: 0.002 },
      { kind: "thermal", talus: 40, iterations: 12, strata: { thickness: 6, hard: 0.4, dip: 4, azimuth: 30, cliff: 80 } },
      // A scarp of harder rock across the valley: the upper valley stands on
      // it and the stream leaves it over a 6 m ledge, the cliffs stage
      // dressing the scarp either side of the fall.
      { kind: "edit", edits: [{ kind: "raise", amount: 6, falloff: 1.5, area: { kind: "polygon", points: [
        { x: -140, y: 140 }, { x: 140, y: 140 }, { x: 140, y: -31 }, { x: 112, y: -36 }, { x: 88, y: -33 }, { x: 66, y: -41 },
        { x: 44, y: -39 }, { x: 22, y: -47 }, { x: 4, y: -44 }, { x: -9, y: -51 }, { x: -18, y: -49 }, { x: -29, y: -55 },
        { x: -47, y: -52 }, { x: -66, y: -58 }, { x: -88, y: -53 }, { x: -110, y: -59 }, { x: -140, y: -54 },
      ] } }] },
      { kind: "shore", width: 1.5 },
      { kind: "water", source: 3000, width: 1.2, maxWidth: 6, depth: 0.3, maxDepth: 1.2, bank: 2, minLength: 20, lakeArea: 200, lakeDepth: 0.5, rock: 2 },
      { kind: "roads", points: [{ x: -40, y: 36 }, { x: 50, y: -60 }, { x: -75, y: -30 }], cost: { grade: 0.12, bridge: 30 }, ford: 1000, deep: 3000, smooth: 12, section: { clearance: 0, reach: 6, cutSlope: 1.5, parts: [
        { name: "path", width: 1.5, layer: 1, on: "ground" },
        { name: "shoulder", width: 0.5, layer: 1, on: "ground" },
        // The bridge's deck and its parapets, a metre high.
        { name: "deck", width: 1.5, top: { x: 0.12, y: 0.12 }, on: "bridge" },
        { name: "parapet", width: 0.5, top: { x: 1.04, y: 1.04 }, on: "bridge" },
      ] } },
      { kind: "cliffs", slope: 50, height: 4, bed: 1.2, joint: 2.5, layer: 2, apron: 3 },
      { kind: "materials", breakup: { wavelength: 24 }, rules: [
        { layer: 0, bands: [{ input: "height", min: 3.4, fade: 0.8, breakup: 0.5 }, { input: "slope", max: 30, fade: 4, breakup: 3 }] },
        { layer: 2, bands: [{ input: "slope", min: 32, max: 90, fade: 4, breakup: 3 }] },
        { layer: 3, bands: [{ input: "height", max: 3.6, fade: 0.8, breakup: 0.5 }, { input: "slope", max: 36, fade: 4 }] },
        { layer: 3, bands: [{ input: "water", max: 1.5, fade: 1, breakup: 0.5 }, { input: "slope", max: 36, fade: 4 }] },
      ] },
    ],
  },
  heightBlend: 0.15,
  layers: [
    { albedo: ref("base/textures/terrain-grass"), tile: 5 },
    { albedo: ref("base/textures/terrain-path"), tile: 3 },
    // Grey limestone (Poly Haven Rock Face 03), on the steep ground and the
    // cliffs' faces.
    {
      albedo: ref("base/terrain/textures/rock_face_03_grey_1k"), normal: ref("base/terrain/textures/rock_face_03_nor_gl_1k"),
      color: [0.82, 0.8, 0.77], roughness: 0.9, tile: 8, triplanar: true, antiTiling: 0.5, normalStrength: 1.4, macroTint: 0.5, macroRelief: 0.5,
    },
    // Limestone scree and gravel: the stream's banks and the cliffs' talus
    // aprons.
    {
      albedo: ref("base/terrain/textures/rocks_ground_06_diff_1k"), normal: ref("base/terrain/textures/rocks_ground_06_nor_gl_1k"),
      roughness: 0.95, tile: 4, antiTiling: 0.6, normalStrength: 1.2, macroTint: 0.3, macroRelief: 0.3,
    },
  ],
});
