import { file } from "@origingame/engine/author";
import { beech } from "../../lib/beech.ts";

// Grown in the open at the wood's edge or in a gap: low, on a short crooked stem, leafy to the ground.
export default file.model(beech("beech-low", {
  bark: "tall", seed: 51, stand: 0, opening: 0, dead: 0.04, broken: 0.05, leaf: 0.05, area: 3, foot: 0.06,
  trunk: { length: 5.6, radius: 0.1, children: 20 }, branches: [{ length: 2.5, children: 8 }, { length: 1.2, children: 9 }], twig: 0.7,
}));
