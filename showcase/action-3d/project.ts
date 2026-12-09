import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Ashfall Keep",
  id: "action-3d",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  scene: "keep",
  scenes: { keep: ref("base/scenes/keep"), gate: ref("base/scenes/gate") },
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  // Median ceilings at about 2.5x a scripted duel's medians.
  perf: { "cpu ticks": 21, "cpu physics": 1.5, "cpu ui": 2.7, "cpu game systems": 3.2, "cpu engine systems": 10.6 },
  look: ref("base/looks/action-3d"),
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "3d",
    genre: "arena",
    view: "third-person-3d",
    look: "cinematic",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "single",
    lang: ["en", "zh-CN"],
    music: "orchestral",
  },
});
