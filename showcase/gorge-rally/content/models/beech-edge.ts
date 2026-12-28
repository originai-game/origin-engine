import { file } from "@origingame/engine/author";
import { beech } from "../../lib/beech.ts";

// Grown at the wood's edge with light on one side of it all its life: tall, and limbed to the ground.
export default file.model(beech("beech-edge", {
  bark: "tall", seed: 83, stand: 0, opening: 0.15, dead: 0.05, broken: 0.06, leaf: 0.075, area: 4, foot: 0.05,
  trunk: { length: 10, radius: 0.24, children: 26 }, branches: [{ length: 4, children: 10 }, { length: 1.9, children: 12 }], twig: 0.8,
}));
