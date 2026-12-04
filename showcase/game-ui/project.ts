import { ref } from '@origingame/engine/author';
import { defineProject } from "@origingame/engine/author";
import { SCREENS } from "./lib/screens.ts";

export default defineProject({
  name: "Game UI",
  id: "game-ui",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: SCREENS,

  ui: {
  "pack": "@themes/fantasy"
},
  publish: { probe: "player", out: "dist" },
  create: {
  "form": "3d",
  "genre": "rpg",
  "view": "third-person-3d",
  "ui": "fantasy",
  "platform": "desktop",
  "input": "keyboard-mouse",
  "players": "single",
  "lang": [
    "en",
    "zh"
  ],
  "music": "ambient"
},
  "schemas": [ "src/schema/items.ts"],
  "scenes": { "kit": ref('base/kit/stage')},
  "scene": "kit"
});
