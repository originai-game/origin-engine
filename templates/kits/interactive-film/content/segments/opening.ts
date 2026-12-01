import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 4,
  tracks: [
    { kind: "video", keys: [{ time: 0, value: { video: ref("base/clips/opening") } }] },
    {
      kind: "caption",
      keys: [
        { time: 0.1, value: { end: 1.7, speaker: "Watcher", text: "Midnight at the archive gate. A wax seal glints beside the arch." } },
        { time: 1.8, value: { end: 3.2, speaker: "Watcher", text: "Hold your post, or step into the lantern courtyard?" } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.1, value: { end: 1.7, speaker: "守夜人", text: "子夜时分，档案馆门前。石拱旁闪着一枚蜡封。" } },
            { time: 1.8, value: { end: 3.2, speaker: "守夜人", text: "原地守候，还是步入提灯庭院？" } },
          ],
        },
      },
    },
    {
      kind: "hotspot",
      keys: [
        { time: 0.3, value: { id: "seal", kind: "inspect", shape: "circle", rect: [0.68, 0.28, 0.12, 0.2], label: "?" } },
        { time: 3.0, value: { id: "seal", off: true } },
      ],
    },
    {
      kind: "marker",
      keys: [
        { time: 0.8, value: { name: "flow.open" } },
        { time: 2.6, value: { name: "flow.lock" } },
        { time: 3.2, value: { name: "flow.cut" } },
      ],
    },
  ],
});
