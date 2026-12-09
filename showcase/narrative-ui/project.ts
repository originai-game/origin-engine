import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "The Archivist's Study",
  id: "narrative-ui",
  entry: "src/main.ts",
  schemas: ["src/schema/evidence.ts"],
  tick: 60,
  seed: 1,
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  look: ref("base/looks/realistic-indoor"),
  perf: {
    "cpu ticks": 13,
    "cpu ui": 3,
    "cpu game systems": 4,
    "cpu engine systems": 4.5,
    "cpu render build": 5,
  },
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "3d",
    genre: "adventure",
    view: "first-person-3d",
    look: "realistic-indoor",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "single",
    lang: ["en", "ar", "zh-CN"],
    music: "ambient",
  },
});
