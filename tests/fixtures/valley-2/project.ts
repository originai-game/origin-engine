import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Valley 2",
  id: "valley-2",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
  "form": "3d",
  "genre": "open-world",
  "view": "first-person-3d",
  "platform": "desktop",
  "input": "keyboard-mouse",
  "players": "single",
  "lang": [
    "zh"
  ],
  "music": "ambient"
},
});
