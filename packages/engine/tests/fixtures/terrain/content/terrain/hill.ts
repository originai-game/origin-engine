import { file, ref } from '@origingame/engine/author';

// A 64 m hill: 129 × 129 half-metre samples from 0 to 10 m, its foot
// fading to the edge, worn by water.
export default file.terrain({
  generate: {
    size: { x: 64, y: 64 }, columns: 129, rows: 129, seed: 2,
    noise: { minHeight: 0, maxHeight: 10, octaves: 4, frequency: 1.5, gain: 0.45, mask: { kind: 'island', falloff: 0.8 } },
    stages: [{ kind: 'erosion', steps: 30, erosion: 0.002 }],
  },
  tile: 64,
  layers: [{ albedo: ref('base/textures/grass'), tile: 4, roughness: 0.9, ground: 'dirt', soft: { depth: 0, dust: 0.5 } }],
});
