import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Duskacre Co-op",
  id: "online-2d",
  entry: "src/main.ts",
  schemas: ["src/schema/goods.ts"],
  tick: 60,
  seed: 1,
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  server: { entry: "server/main.ts", contract: "schemas/server.ts", db: "schemas/db.ts" },
  perf: {
    "cpu ticks": 35,
    "cpu physics": 1.5,
    "cpu ui": 4,
    "cpu game systems": 9.5,
    "cpu engine systems": 20,
    "cpu render build": 3,
  },
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "2d",
    genre: "farming",
    view: "top-down-2d",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "online-lockstep",
    lang: ["en", "zh-CN"],
  },
});
