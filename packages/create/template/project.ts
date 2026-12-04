import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Origin Game",
  id: "origin-game",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: {
    title: "0:shell_show:title", menu: "0:shell_show:menu",
    playing: "0:shell_show:playing", paused: "0:shell_show:paused",
    settings: "0:shell_show:settings", controls: "0:shell_show:controls", credits: "0:shell_show:credits",
  },
  // The title screen is the game's own gate: its press starts play and unlocks the audio.
  publish: { probe: "player", out: "dist", gate: "none" },
});
