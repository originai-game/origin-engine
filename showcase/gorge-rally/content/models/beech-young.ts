import { file } from "@origingame/engine/author";
import { beech } from "../../lib/beech.ts";

// A sapling, leafy to the ground. It is drawn at a tenth to a third of this size, so its leaves are written large.
export default file.model(beech("beech-young", {
  bark: "tall", seed: 37, stand: 0, opening: 0, dead: 0, broken: 0.05, leaf: 0.3, area: 3.2,
  trunk: { length: 13, radius: 0.2, children: 15 }, branches: [{ length: 4.6, children: 7 }, { length: 2.4, children: 9 }], twig: 1.6,
}));
