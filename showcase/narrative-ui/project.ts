import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "The Archivist's Study",
  id: "narrative-ui",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: {
    title: "0:shell_show:title",
    menu: "0:shell_show:menu",
    playing: "0:shell_show:playing",
    paused: "0:shell_show:paused",
    settings: "0:shell_show:settings",
  },
  look: ref("base/looks/realistic-indoor"),
  ui: {
    seeds: {
      primary: "#c99244",
      neutral: "#6f6862",
    },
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
