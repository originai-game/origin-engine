import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "The Last Light",
  "look": {
    "$ogRef": "base/looks/the-last-light"
  },
  "ui": {
    "seeds": {
      "primary": "#2f9c8a",
      "neutral": "#8a8577"
    }
  },
  "id": "the-last-light",
  "entry": "src/main.ts",
  "tick": 60,
  "seed": 1,
  "publish": {
    "probe": "player",
    "out": "dist"
  },
  "create": {
    "genre": "open-world",
    "view": "third-person-3d",
    "look": "low-poly",
    "ui": "default",
    "platform": "desktop",
    "input": "keyboard-mouse",
    "players": "single",
    "lang": [
      "en"
    ],
    "music": "ambient"
  }
});
