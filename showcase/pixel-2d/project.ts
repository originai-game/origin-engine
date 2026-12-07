import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Emberwood Cavern",
  id: "pixel-2d",
  entry: "src/main.ts",
  tick: 60,
  seed: 7,
  screens: {
    title: "0:show:title",
    playing: "0:show:playing",
    paused: "0:show:paused",
  },
  look: ref("base/look"),
  ui: {
    pack: ref("@styles/pixel-crisp"),
    seeds: {
      primary: "#e8a038",
      accent: "#d9534f",
      neutral: "#3c354c",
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
