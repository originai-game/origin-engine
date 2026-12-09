import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Emberwood Cavern",
  id: "pixel-2d",
  entry: "src/main.ts",
  schemas: ["src/schema/items.ts"],
  tick: 60,
  seed: 7,
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  look: ref("base/look"),
  perf: {
    "cpu ticks": 27,
    "cpu physics": 10.5,
    "cpu ui": 2.5,
    "cpu game systems": 5,
    "cpu engine systems": 8.5,
    "cpu render build": 2,
  },
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "2d",
    genre: "platformer",
    view: "side-2d",
    look: "pixel",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "single",
    lang: ["en"],
  },
});
