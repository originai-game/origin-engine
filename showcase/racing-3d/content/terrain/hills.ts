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
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "height", min: -1000, max: 3.5, fade: 1.5 }] },
        { layer: 1, bands: [{ input: "height", min: 3.5, max: 1000, fade: 1.5 }] },
      ] },
    ],
  },
  layers: [
    {
      albedo: tex("grass-diff"),
      normal: tex("grass-nor"),
      color: [0.58, 0.72, 0.45],
      roughness: 0.92,
      tile: 7,
      antiTiling: 0.65,
      macroTint: 0.45,
      macroRelief: 0.4,
    },
    {
      albedo: tex("gravel-diff"),
      normal: tex("gravel-nor"),
      color: [0.76, 0.72, 0.66],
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
