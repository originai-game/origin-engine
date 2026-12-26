import { file } from "@origingame/engine/author";

const maps = (name: string) => ({ map: `textures/${name}.jpg`, normalMap: `textures/${name}-normal.png` });

// The bridge's masonry and roadway. The road itself is the graded ground.
export default file.materials({ materials: [
  { name: "stone", labels: ["stone", "break"], tile: [1.6, 1.6], surface: { ...maps("stone"), roughness: 0.88 } },
  { name: "paving", labels: ["paving"], tile: [2.6, 2.6], surface: { ...maps("paving"), roughness: 0.9 } },
  { name: "mortar", labels: ["mortar"], surface: { color: [0.24, 0.22, 0.19], roughness: 0.95 } },
] });
