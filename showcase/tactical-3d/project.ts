import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Aegis Outpost",
  id: "tactical-3d",
  entry: "src/main.ts",
  tick: 60,
  seed: 19,
  look: ref("base/looks/arctic-night"),
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  perf: {
    "cpu ticks": 14,
    "cpu physics": 5,
    "cpu ui": 3,
    "cpu game systems": 5,
    "cpu engine systems": 7,
    "cpu render build": 6,
  },
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "3d",
    genre: "strategy",
    view: "isometric-2.5d",
    look: "realistic-outdoor",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "single",
    lang: ["en"],
    music: "ambient",
  },
});
