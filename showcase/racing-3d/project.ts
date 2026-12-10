import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Ridgeline Rally",
  id: "racing-3d",
  entry: "src/main.ts",
  schemas: ["src/schema/car.ts"],
  tick: 60,
  seed: 1,
  scene: "circuit",
  look: ref("base/looks/ridgeline"),
  scenes: { circuit: ref("base/scenes/circuit"), garage: ref("base/scenes/garage") },
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  perf: {
    "cpu ticks": 18,
    "cpu physics": 2,
    "cpu ui": 3.5,
    "cpu game systems": 9,
    "cpu engine systems": 5,
    "cpu render build": 6,
  },
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "3d",
    genre: "racing",
    view: "third-person-3d",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "single",
    lang: ["en", "zh-CN"],
    music: "electronic",
  },
});
