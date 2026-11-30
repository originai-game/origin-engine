// R6's forest fixture: palms from near to far, the far ones drawn as their
// impostor (content/models/palm.ts).
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Forest fixture",
  "id": "forest-fixture",
  "entry": "src/main.ts",
  "tick": 60,
  "seed": 1
});
