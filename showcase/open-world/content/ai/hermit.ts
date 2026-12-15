import { file } from "@origingame/engine/author";
import { GROTTO_CHAMBER } from "../../lib/landmarks.ts";

// The grotto's hermit: he walks to his hearth in the chamber; seeing the
// explorer, he comes to greet it and stays by it while he sees it; losing
// sight of it, he goes back to his hearth.
export default file.behaviour({
  name: "hermit",
  keys: { hearth: [GROTTO_CHAMBER.x, GROTTO_CHAMBER.y, GROTTO_CHAMBER.z] },
  root: {
    kind: "machine",
    initial: "home",
    states: [
      {
        name: "home",
        body: { kind: "action", name: "walk to the hearth", action: { kind: "move-to", key: "hearth" } },
        transitions: [{ to: "greet", checks: [{ operand: "sees", op: "truthy" }] }],
      },
      {
        name: "greet",
        body: { kind: "action", name: "come to the explorer", action: { kind: "chase", key: "target", reach: 2.5 } },
        transitions: [{ to: "home", checks: [{ operand: "sees", op: "is", value: false }] }],
      },
    ],
  },
});
