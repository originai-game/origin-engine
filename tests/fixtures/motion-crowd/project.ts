// A test fixture, not a template: og.motion's family runtime with people and
// animals in one scene (assets pinned private).
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Motion crowd",
  "id": "motion-crowd",
  "entry": "src/main.ts",
  "tick": 30,
  "seed": 1
});
