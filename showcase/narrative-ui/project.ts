import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "The Archivist's Study",
  id: "narrative-ui",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  look: ref("base/looks/realistic-indoor"),
  ui: {
    pack: ref("@styles/cozy-wood"),
    seeds: {
      primary: "#c99244",
      accent: "#8c4a2f",
      neutral: "#3d2e24",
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
