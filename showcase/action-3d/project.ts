import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Ashfall Keep",
  id: "action-3d",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  // The start scene declares the courtyard's streaming group (content/scenes/keep.ts).
  scene: "keep",
  scenes: { keep: ref("base/scenes/keep") },
  screens: {
  "title": "0:shell_show:title",
  "menu": "0:shell_show:menu",
  "playing": "0:shell_show:playing",
  "paused": "0:shell_show:paused",
  "settings": "0:shell_show:settings",
  "controls": "0:shell_show:controls",
  "credits": "0:shell_show:credits",
  // The duel, shot at its moments (ticks from the facts: firstHit 259, firstHeavy 312, firstDodge 439, firstKill 598).
  "approach": "0:shell_show:playing;0:duel;2.4:screenshot",
  "hit": "0:shell_show:playing;0:duel;4.37:screenshot",
  "heavy": "0:shell_show:playing;0:duel;5.27:screenshot",
  "roll": "0:shell_show:playing;0:duel;7.5:screenshot",
  "kill": "0:shell_show:playing;0:duel;10.1:screenshot",
  "aftermath": "0:shell_show:playing;0:duel;17.5:screenshot"
},
  look: ref("base/looks/action-3d"),
  ui: {
  "seeds": {
    "primary": "#2f9c8a",
    "neutral": "#8a8577"
  }
},
  publish: { probe: "player", out: "dist" },
  create: {
  "form": "3d",
  "genre": "arena",
  "view": "third-person-3d",
  "look": "low-poly",
  "ui": "default",
  "platform": "desktop",
  "input": "keyboard-mouse",
  "players": "single",
  "lang": [
    "en",
    "zh-CN"
  ],
  "music": "orchestral"
},
});
