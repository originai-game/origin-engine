import { file } from "@origingame/engine/author";
import { beech } from "../../lib/beech.ts";

// Drawn up among others: a clear stem under a small crown.
export default file.model(beech("beech-tall", {
  bark: "tall", seed: 23, stand: 4.5, opening: 0, dead: 0.1, broken: 0.08, leaf: 0.08, area: 3.8,
  trunk: { length: 13, radius: 0.27, children: 14 }, branches: [{ length: 3, children: 8 }, { length: 1.7, children: 14 }], twig: 0.8,
}));
