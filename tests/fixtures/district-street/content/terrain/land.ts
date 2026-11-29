import { file } from "@origingame/engine/author";

export default file.terrain({
  generate: { size: { x: 512, y: 512 }, columns: 257, rows: 257, noise: { maxHeight: 0 } },
  tile: 128,
  layers: [{ color: [0.18,0.22,0.1], roughness: 0.95, tile: 8 }],
});
