import { file, ref } from "@origingame/engine/author";
import { GROTTO_NAV_BOUNDS } from "../../lib/grotto.ts";

// The shore outside the grotto and its floor inside: the island (its holes
// left out) and the grotto's rock, baked for one walking agent.
export default file.navmesh({
  agents: [{ radius: 0.4, height: 1.8, climb: 0.5, slope: 40 }],
  cellSize: 0.25,
  cellHeight: 0.1,
  tileSize: 32,
  bounds: GROTTO_NAV_BOUNDS,
  terrains: [{ terrain: ref("base/terrain/island") }],
  models: [{ model: ref("base/models/grotto") }],
});
