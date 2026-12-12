import { file, ref } from "@origingame/engine/author";

const square = (r: number) => ({
  kind: "polygon" as const,
  points: [{ x: -r, y: -r }, { x: r, y: -r }, { x: r, y: r }, { x: -r, y: r }],
});

// A single range at 4 m per sample. The near ridges retain their relief at
// a lower scale, with the full-height rock faces rising behind them.
export default file.terrain({
  collision: false,
  castShadows: false,
  generate: {
    size: { x: 512, y: 512 }, columns: 129, rows: 129, seed: 31,
    noise: {
      minHeight: 4, maxHeight: 64, frequency: 5.5, octaves: 4, gain: 0.48,
      warp: 0.32, mask: { kind: "ridge", strength: 0.8 },
    },
    stages: [
      { kind: "thermal", talus: 48, iterations: 2 },
      { kind: "edit", edits: [
        { kind: "flatten", area: square(116), height: 0, strength: 0.68, falloff: 76 },
        // Tuck the inner lip below the entire 160 m track tile, corners included.
        { kind: "flatten", area: square(84), height: -4, falloff: 32 },
        { kind: "hole", area: square(64) },
      ] },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "height", max: 14, fade: 8, breakup: 5 }] },
        { layer: 1, bands: [{ input: "height", min: 22, fade: 8, breakup: 5 }] },
        // Snow collects on high shoulders, leaving the steep ribs exposed.
        { layer: 2, weight: 8, bands: [
          { input: "height", min: 44, fade: 5, breakup: 6 },
          { input: "slope", max: 38, fade: 14 },
        ] },
      ] },
    ],
  },
  layers: [
    { albedo: ref("base/textures/grass-diff"), color: [0.23, 0.43, 0.46], roughness: 0.95, tile: 16 },
    {
      albedo: ref("base/textures/gravel-diff"), normal: ref("base/textures/gravel-nor"),
      color: [0.48, 0.62, 0.78], roughness: 0.94, tile: 22, macroTint: 0.4,
    },
    { color: [0.79, 0.87, 0.98], roughness: 0.84 },
  ],
});
