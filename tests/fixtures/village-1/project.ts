import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Village 1",
  id: "village-1",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
  "form": "3d",
  "genre": "open-world",
  "view": "third-person-3d",
  "platform": "desktop",
  "input": "keyboard-mouse",
  "players": "single",
  "lang": [
    "zh"
  ],
  "music": "ambient"
},
});
