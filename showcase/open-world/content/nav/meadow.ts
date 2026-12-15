import { file, ref } from "@origingame/engine/author";

// The 72 m square around the hearth shrine. The grove adds its obstacles at spawn.
export default file.navmesh({
  agents: [{ radius: 0.4, height: 1.2, climb: 0.4, slope: 35 }],
  cellSize: 0.5,
  cellHeight: 0.2,
  tileSize: 32,
  bounds: { min: [-36, -10, -40], max: [36, 80, 32] },
  terrains: [{ terrain: ref("base/terrain/island") }],
});
