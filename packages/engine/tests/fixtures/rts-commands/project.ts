import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "RTS Commands",
  "id": "rts-commands",
  "entry": "src/main.ts",
  "create": {
    "form": "2d"
  },
  "tick": 60,
  "seed": 1
});
