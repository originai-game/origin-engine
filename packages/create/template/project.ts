import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Origin Game",
  id: "origin-game",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
    settings: "0:show:settings",
  },
  publish: { probe: "player", out: "dist", gate: "none" },
});
