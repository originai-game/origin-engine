import { file } from "@origingame/engine/author";
import { beech } from "../../lib/beech.ts";

// Grown old: thick, crooked and open-crowned, dead limbs in it.
export default file.model(beech("beech-old", {
  bark: "old", seed: 11, stand: 8, opening: 0.35, dead: 0.18, broken: 0.14, leaf: 0.075, area: 3.6,
  trunk: { length: 10.5, radius: 0.44, children: 13 }, branches: [{ length: 4.8, children: 8 }, { length: 2.3, children: 14 }], twig: 0.8,
}));
