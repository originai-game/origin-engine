import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Alpine Rally",
  id: "gorge-rally",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  scene: "valley",
  scenes: { valley: ref("base/scenes/valley") },
  screens: {
  "title": "0:show:title",
  "playing": "0:show:playing",
  "paused": "0:show:paused",
  "settings": "0:show:settings"
},
  look: ref("base/looks/gorge-rally"),
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
  "form": "3d",
  "genre": "racing",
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
