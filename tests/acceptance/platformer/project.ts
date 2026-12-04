// A release acceptance game (scripts/release.sh verify, docs/release.md §3):
// a 2D pixel platformer. art.ts writes its assets/ first.
import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Acceptance platformer",
  id: "acceptance-platformer",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  look: ref("base/looks/platformer"),
  create: { form: "2d", view: "side-2d", look: "pixel", lang: ["en"] },
});
