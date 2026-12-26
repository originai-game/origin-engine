import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Storm Harbour",
  id: "storm-harbour",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: {
  "title": "show:title",
  "playing": "show:playing",
  "paused": "show:paused",
  "settings": "show:settings"
},
  look: ref("base/looks/storm-harbour"),
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
  "form": "3d",
  "genre": "open-world",
  "view": "third-person-3d",
  "look": "cinematic",
  "platform": "desktop",
  "input": "keyboard-mouse",
  "players": "single",
  "lang": [
    "en",
    "zh-CN"
  ],
  "music": "orchestral"
},
});
