import { file, ref } from "@origingame/engine/author";

const tex = (name: string) => ref(`base/textures/${name}`);

// Rolling alpine hills, 160 m square, a sample every 1.25 m; grass in the
// hollows, rocky alpine gravel on the crests, and paved PBR asphalt for the
// starting road and circuit (layer 2, painted by src/hills.ts and src/course.ts).
export default file.terrain({
  generate: {
    size: { x: 160, y: 160 }, columns: 129, rows: 129, seed: 7,
    noise: { minHeight: 0, maxHeight: 6, octaves: 3, frequency: 1.5, gain: 0.4 },
    stages: [
      { kind: "materials", breakup: { wavelength: 16, octaves: 4 }, rules: [
        { layer: 0, bands: [{ input: "height", max: 4.6, fade: 2, breakup: 1.2 }] },
        { layer: 1, weight: 0.48, bands: [{ input: "noise", min: 0.32, fade: 0.36 }] },
        { layer: 1, bands: [
          { input: "height", min: 5, fade: 2.2, breakup: 1.2 },
          { input: "slope", min: 6, fade: 5, breakup: 3 },
        ] },
      ] },
      { kind: "edit", edits: [
        { kind: "paint", layer: 1, strength: 0.54, falloff: 2.4,
          area: { kind: "path", width: 11, points: [{ x: 0, y: -46 }, { x: 0, y: -6 }] } },
      ] },
    ],
  },
  layers: [
    {
      albedo: tex("grass-diff"),
      normal: tex("grass-nor"),
      color: [0.21, 0.51, 0.37],
      roughness: 0.92,
      tile: 7,
      antiTiling: 0.65,
      macroTint: 0.45,
      macroRelief: 0.4,
    },
    {
      albedo: tex("gravel-diff"),
      normal: tex("gravel-nor"),
      color: [0.34, 0.63, 0.89],
      roughness: 0.94,
      tile: 6,
      antiTiling: 0.6,
      macroTint: 0.35,
      macroRelief: 0.35,
    },
    {
      albedo: tex("asphalt-diff"),
      normal: tex("asphalt-nor"),
      color: [0.9, 0.91, 0.94],
      roughness: 0.72,
      tile: 4.5,
      antiTiling: 0.4,
      macroTint: 0.2,
      macroRelief: 0.25,
    },
  ],
});
