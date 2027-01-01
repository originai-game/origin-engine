import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "雨夜街区",
  id: "rain-street",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: {
  "title": "show:title",
  "playing": "show:playing",
  "paused": "show:paused",
  "settings": "show:settings"
},
  server: { entry: "server/main.ts", contract: "server/contract.ts" },
  look: ref("base/looks/rain-street"),
  publish: { loading: { color: "#07090d" }, probe: "player", out: "dist", gate: "none" },
  create: {
  "form": "3d",
  "genre": "rpg",
  "view": "third-person-3d",
  "look": "realistic-indoor",
  "platform": "desktop",
  "input": "keyboard-mouse",
  "players": "single",
  "lang": [
    "zh-CN",
    "en"
  ],
  "music": "ambient"
},
});
