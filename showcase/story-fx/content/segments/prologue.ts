import { file, ref } from "@origingame/engine/author";

// Prologue: the flight over the sea of clouds to the Archive, on film. The
// narrator's captions (en, zh) ride over it and the theme swells in.
const en = [
  { time: 0.6, value: { end: 3.6, text: "Above the sea of clouds, one tower still keeps its lights." } },
  { time: 3.9, value: { end: 6.8, text: "The Archive of Embers — where every spell ever cast is written in flame." } },
  { time: 7.1, value: { end: 9.6, text: "Tonight, its oldest flame begins to fail." } },
];
const zh = [
  { time: 0.6, value: { end: 3.6, text: "云海之上，唯有一座高塔仍亮着灯火。" } },
  { time: 3.9, value: { end: 6.8, text: "余烬书库——世间施展过的每一道法术，都以火焰写在这里。" } },
  { time: 7.1, value: { end: 9.6, text: "今夜，它最古老的那团火开始熄灭。" } },
];

export default file.timeline({
  duration: 10,
  tracks: [
    { kind: "video", keys: [{ time: 0, value: { video: ref("base/video/prologue") } }] },
    { kind: "caption", keys: en, locales: { zh: { keys: zh } } },
    { kind: "music", keys: [{ time: 0, value: { sound: ref("base/music/theme"), fadeIn: 2.5, volume: 0.8 } }] },
    { kind: "audio", keys: [{ time: 0.2, value: { sound: ref("base/sfx/wind"), volume: 0.55 } }] },
    { kind: "transition", keys: [{ time: 0, value: { kind: "fade", mode: "in", duration: 1.2, color: [0, 0, 0] } }] },
    { kind: "marker", keys: [{ time: 10, value: { name: "flow.cut" } }] },
  ],
});
