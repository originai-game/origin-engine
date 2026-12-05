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
  "title": "0:shell_show:title;1:screenshot",
  "menu": "0:shell_show:menu;1:screenshot",
  "playing": "0:shell_show:playing;1:screenshot",
  "paused": "0:shell_show:paused;1:screenshot",
  "settings": "0:shell_show:settings;1:screenshot",
  "controls": "0:shell_show:controls;1:screenshot",
  "credits": "0:shell_show:credits;1:screenshot",
  // The duel, shot at its moments (ticks from the facts: firstHit 259, firstHeavy 312, firstDodge 407, firstKill 625).
  "approach": "0:shell_show:playing;0:duel;2.4:screenshot",
  "hit": "0:shell_show:playing;0:duel;4.37:screenshot",
  "heavy": "0:shell_show:playing;0:duel;5.27:screenshot",
  "roll": "0:shell_show:playing;0:duel;6.97:screenshot",
  "kill": "0:shell_show:playing;0:duel;10.55:screenshot",
  "aftermath": "0:shell_show:playing;0:duel;17.5:screenshot",
  // The yard: a slash splits the stacked crates (drill:crates:slash puts the knight at them and swings; by 1.2 s the crate lies torn open).
  "splinters": "0:shell_show:playing;0:drill:crates:slash;1.2:screenshot"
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
