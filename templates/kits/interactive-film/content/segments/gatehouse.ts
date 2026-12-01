import { file, ref } from "@origingame/engine/author";

// Live gatehouse beat with a timed QTE reflex prompt.
export default file.timeline({
  duration: 4,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/courtyard") } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [-1.8, 1.7, 6.8], target: [0.1, 1.0, 0], fov: 46 } },
        { time: 3.4, ease: "power2.inOut", value: { position: [-0.45, 1.35, 4.5], target: [0.25, 1.0, 0], fov: 38 } },
      ],
    },
    {
      kind: "caption",
      keys: [
        { time: 0.1, value: { end: 1.6, speaker: "Watcher", text: "Footsteps ring beneath the arch. Answer the lantern now!" } },
        { time: 1.7, value: { end: 3.1, speaker: "Watcher", text: "Hesitate and the watch closes until dawn." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.1, value: { end: 1.6, speaker: "守夜人", text: "石拱下传来脚步声——立刻举灯回应！" } },
            { time: 1.7, value: { end: 3.1, speaker: "守夜人", text: "一旦迟疑，守夜便会就此落幕。" } },
          ],
        },
      },
    },
    {
      kind: "marker",
      keys: [
        { time: 0.6, value: { name: "flow.open" } },
        { time: 2.6, value: { name: "flow.lock" } },
        { time: 3.2, value: { name: "flow.cut" } },
      ],
    },
  ],
});
