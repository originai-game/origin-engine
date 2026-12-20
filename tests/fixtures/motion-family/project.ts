// A test fixture, not a template: og.motion's skeleton families
// on og-motion-train's files (assets pinned private).
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Motion family",
  "id": "motion-family",
  "entry": "src/main.ts",
  "tick": 30,
  "seed": 1
});
