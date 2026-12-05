import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "FX Showcase",
  "look": {
    "$ogRef": "base/looks/fx-showcase"
  },
  "ui": {
    "pack": {
      "$ogRef": "base/styles/candy"
    },
    "seeds": {
      "primary": "#2f9c8a",
      "neutral": "#8a8577"
    }
  },
  "id": "fx-showcase",
  "entry": "src/main.ts",
  "tick": 60,
  "seed": 1,
  "publish": {
    "probe": "player",
    "out": "dist"
  },
  "create": {
    "form": "3d",
    "genre": "open-world",
    "view": "third-person-3d",
    "look": "low-poly",
    "platform": "desktop",
    "input": "keyboard-mouse",
    "players": "single",
    "lang": [
      "en"
    ],
    "music": "ambient"
  }
});
