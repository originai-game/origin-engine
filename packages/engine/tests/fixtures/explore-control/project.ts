import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Explore control",
  "id": "explore-control",
  "entry": "src/main.ts",
  "create": {
    "form": "2d"
  },
  "tick": 60,
  "seed": 7
});
