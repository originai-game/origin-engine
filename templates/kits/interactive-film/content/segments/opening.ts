import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 9.0,
  tracks: [
    { kind: "video", keys: [{ time: 0, value: { video: ref("base/clips/opening") } }] },
    {
      kind: "caption",
      keys: [
        { time: 0.3, value: { end: 3.4, speaker: "Watcher", text: "Midnight at the archive gate. A wax seal glints beside the stone arch." } },
        { time: 3.6, value: { end: 7.4, speaker: "Watcher", text: "Inspect the seal, hold your post, or step into the lantern courtyard?" } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.3, value: { end: 3.4, speaker: "守夜人", text: "子夜时分，档案馆门前。石拱旁闪着一枚蜡封。" } },
            { time: 3.6, value: { end: 7.4, speaker: "守夜人", text: "查验蜡封，守住石拱门，还是步入提灯庭院？" } },
          ],
        },
      },
    },
    {
      kind: "hotspot",
      keys: [
        { time: 0.4, value: { id: "seal", kind: "inspect", shape: "circle", rect: [0.68, 0.28, 0.14, 0.22], label: "Wax Seal" } },
        { time: 7.4, value: { id: "seal", off: true } },
      ],
    },
    {
      kind: "marker",
      keys: [
        { time: 1.6, value: { name: "flow.open" } },
        { time: 7.6, value: { name: "flow.lock" } },
        { time: 8.4, value: { name: "flow.cut" } },
      ],
    },
  ],
});
