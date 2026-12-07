import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Vaelen Reach",
  id: "open-world",
  entry: "src/main.ts",
  tick: 60,
  seed: 42,
  screens: {
    title: "0:shell_show:title",
    menu: "0:shell_show:menu",
    playing: "0:shell_show:playing",
    paused: "0:shell_show:paused",
    settings: "0:shell_show:settings",
  },
  look: ref("base/looks/realistic-outdoor"),
  ui: {
    seeds: {
      primary: "#3a8f7a",
      neutral: "#6f7774",
    },
  },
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
