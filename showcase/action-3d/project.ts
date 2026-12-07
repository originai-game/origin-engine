import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Ashfall Keep",
  id: "action-3d",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  scene: "keep",
  scenes: { keep: ref("base/scenes/keep") },
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  look: ref("base/looks/action-3d"),
  ui: {
    pack: ref("@styles/dark-fantasy"),
    seeds: {
      primary: "#d99b38",
      accent: "#a83232",
      neutral: "#2d241c",
    },
  },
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
