import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Siege Night",
  id: "siege-night",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  scene: "siege",
  scenes: { siege: ref("base/scenes/siege") },
  screens: { title: "0:show:title", playing: "0:show:playing", paused: "0:show:paused" },
  look: ref("base/looks/siege"),
  publish: { probe: "player", out: "dist", gate: "none" },
  create: {
    form: "3d",
    genre: "action",
    view: "third-person-3d",
    look: "cinematic",
    platform: "desktop",
    input: "keyboard-mouse",
    players: "single",
    lang: ["zh-CN", "en"],
    music: "orchestral",
  },
});
