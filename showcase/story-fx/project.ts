import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Embers of the Archive",
  id: "story-fx",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  // `sfx_hold:8` turns to the volume again at 8 s, once a web build's stage
  // pack has landed, so each host shoots the same moment of its exhibit.
  screens: {
    "title": "0:shell_show:title;1.5:screenshot",
    "prologue": "0:shell_show:playing;0:sfx_play:prologue;4.6:screenshot",
    "prologue-zh": "0:sfx_locale:zh;0:shell_show:playing;0:sfx_play:prologue;8.2:screenshot",
    "vigil-crane": "0:shell_show:playing;0:sfx_play:vigil;2.6:screenshot",
    "vigil-orin": "0:shell_show:playing;0:sfx_play:vigil;0:sfx_auto;8.4:screenshot",
    "vigil-choice": "0:shell_show:playing;0:sfx_play:vigil;0:sfx_auto;21.5:screenshot",
    "vigil-zh": "0:sfx_locale:zh;0:shell_show:playing;0:sfx_play:vigil;0:sfx_auto;11.2:screenshot",
    "rite-flame": "0:shell_show:playing;0:sfx_play:rite_flame;3.6:screenshot;7.5:screenshot",
    "rite-storm": "0:shell_show:playing;0:sfx_play:rite_storm;3.7:screenshot;6.0:screenshot",
    "rite-frost": "0:shell_show:playing;0:sfx_play:rite_frost;3.8:screenshot;7.0:screenshot",
    "volume-01": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:0;0:sfx_hold:8;9.4:screenshot",
    "volume-02": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:1;0:sfx_hold:8;8.7:screenshot",
    "volume-03": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:2;0:sfx_hold:8;9.4:screenshot",
    "volume-04": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:3;0:sfx_hold:8;9.4:screenshot",
    "volume-05": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:4;0:sfx_hold:8;9.4:screenshot",
    "volume-06": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:5;0:sfx_hold:8;9.4:screenshot",
    "volume-07": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:6;0:sfx_hold:8;9.4:screenshot",
    "volume-08": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:7;0:sfx_hold:8;8.7:screenshot",
    "volume-09": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:8;0:sfx_hold:8;9.4:screenshot",
    "volume-10": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:9;0:sfx_hold:8;9.4:screenshot",
    "volume-11": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:10;0:sfx_hold:8;9.4:screenshot",
    "volume-12": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:11;0:sfx_hold:8;8.7:screenshot",
    "volume-13": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:12;0:sfx_hold:8;10.8:screenshot",
    "volume-14": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:13;0:sfx_hold:8;9.4:screenshot",
    "volume-15": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:14;0:sfx_hold:8;9.4:screenshot",
    "volume-16": "0:shell_show:playing;0:sfx_play:archive;0:sfx_volume:15;0:sfx_hold:8;9.4:screenshot",
  },
  // The film (its flow, the dais, Mira, the music and every VFX pack) is a
  // delivery pack of its own, opened after boot: the boot holds the engine,
  // the title and the shell (src/film.ts).
  packs: [
    {
      id: "stage",
      dependsOn: ["base"],
      include: ["scenes", "segments", "story", "models", "music", "sfx", "sky", "portraits", "stages", "vfx", "fx", "textures", "video"].map((dir) => `base/${dir}/**`),
    },
  ],
  look: ref("base/looks/story-fx"),
  ui: {
  "pack": ref("base/styles/fantasy"),
  "seeds": {
    "primary": "#d8a84e",
    "neutral": "#1d1f33"
  }
},
  publish: { probe: "player", out: "dist" },
  create: {
  "form": "3d",
  "genre": "interactive-film",
  "look": "anime",
  "platform": "desktop",
  "input": "keyboard-mouse",
  "players": "single",
  "lang": [
    "en",
    "zh"
  ],
  "music": "ambient"
},
});
