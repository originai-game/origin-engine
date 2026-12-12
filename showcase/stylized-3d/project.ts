import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Sakura Shrine",
  id: "stylized-3d",
  entry: "src/main.ts",
  tick: 60,
  seed: 7,
  look: ref("base/looks/anime"),
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
    workshop: "0:show:workshop",
  },
  perf: {
    "cpu ticks": 12,
    "cpu physics": 4,
    "cpu ui": 3,
    "cpu game systems": 5,
    "cpu engine systems": 6,
    "cpu render build": 5,
  },
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "3d",
    genre: "action",
    view: "third-person-3d",
    look: "anime",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "single",
    lang: ["en"],
    music: "orchestral",
  },
});
