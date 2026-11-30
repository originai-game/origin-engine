import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Explore combo",
  "id": "explore-combo",
  "entry": "src/main.ts",
  "create": {
    "form": "2d"
  },
  "tick": 60,
  "seed": 7
});
