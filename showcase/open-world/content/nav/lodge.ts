import { file, ref } from "@origingame/engine/author";
import { villageBounds } from "../../lib/carve.ts";

// The village, the warden's lodge among its houses, and the roads between
// them: the island and the village's buildings, their doors sealed and
// linked, baked for one walking agent wherever the island's stages lay the plots.
export default file.navmesh({
  agents: [{ radius: 0.35, height: 1.8, climb: 0.4, slope: 40 }],
  cellSize: 0.2,
  cellHeight: 0.1,
  tileSize: 32,
  bounds: villageBounds(),
  terrains: [{ terrain: ref("base/terrain/island") }],
  scene: ref("base/buildings/village"),
});
