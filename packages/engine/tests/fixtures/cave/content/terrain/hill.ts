import { file } from "@origingame/engine/author";

// A hill of some 45 degrees, 36 m high, that bends along a meadow.
const samples = 193, size = 160;
const heights = Array.from({ length: samples * samples }, (_, i) => {
  const [x, z] = [i % samples, Math.floor(i / samples)].map((k) => (k * size) / (samples - 1) - size / 2) as [number, number];
  const up = Math.min(1, Math.max(0, (4 - z + 4 * Math.sin(x / 22)) / 48));
  return 36 * up * up * (3 - 2 * up) + 0.3 * Math.sin(x / 7) * Math.sin(z / 8);
});

export default file.terrain({
  source: { kind: "heightfield", field: { columns: samples, rows: samples, heights } },
  generate: { size: { x: size, y: size }, columns: samples, rows: samples, seed: 3, stages: [{ kind: "caves" }] },
  layers: [{ color: [0.2, 0.18, 0.15], roughness: 0.9 }],
});
