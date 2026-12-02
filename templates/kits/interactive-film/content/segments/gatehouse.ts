import { file, ref } from "@origingame/engine/author";

// Live gatehouse beat with a timed QTE reflex prompt and trust-gated oath branch.
export default file.timeline({
  duration: 9.0,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/courtyard") } }] },
    {
      kind: "caption",
      keys: [
        { time: 0.3, value: { end: 3.3, speaker: "Watcher", text: "Footsteps ring beneath the arch. The keeper raises a blue flame." } },
        { time: 3.5, value: { end: 7.3, speaker: "Watcher", text: "Answer the lantern in time, invoke the oath, or lower the watch." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.3, value: { end: 3.3, speaker: "守夜人", text: "石拱下传来脚步声。掌灯人举起一盏青灯。" } },
            { time: 3.5, value: { end: 7.3, speaker: "守夜人", text: "及时举灯回应、凭信任宣誓，或放下提灯。" } },
          ],
        },
      },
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
