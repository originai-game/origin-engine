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
    title: "0:shell_show:title",
    menu: "0:shell_show:menu",
    playing: "0:shell_show:playing",
    paused: "0:shell_show:paused",
    settings: "0:shell_show:settings",
  },
  look: ref("base/looks/action-3d"),
  ui: {
    seeds: {
      primary: "#2f9c8a",
      neutral: "#8a8577",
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
