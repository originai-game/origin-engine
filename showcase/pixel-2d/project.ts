import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Emberwood Cavern",
  id: "pixel-2d",
  entry: "src/main.ts",
  tick: 60,
  seed: 7,
  screens: {
    title: "0:shell_show:title",
    menu: "0:shell_show:menu",
    playing: "0:shell_show:playing",
    paused: "0:shell_show:paused",
    settings: "0:shell_show:settings",
  },
  look: ref("base/look"),
  ui: {
    seeds: {
      primary: "#e08438",
      neutral: "#5b556b",
    },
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
