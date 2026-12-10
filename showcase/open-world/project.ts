import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Vaelen Reach",
  id: "open-world",
  entry: "src/main.ts",
  schemas: ["src/schema/relics.ts", "src/schema/shrines.ts"],
  perf: { "cpu ticks": 100, "cpu physics": 57, "cpu game systems": 15, "cpu engine systems": 15, "cpu ui": 11.5 },
  tick: 60,
  seed: 42,
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  look: ref("base/looks/realistic-outdoor"),
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "3d",
    genre: "adventure",
    view: "third-person-3d",
    look: "realistic-outdoor",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "single",
    lang: ["en"],
    music: "ambient",
  },
});
