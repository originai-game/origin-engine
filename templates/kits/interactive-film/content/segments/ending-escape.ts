import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 3,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/escape") } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [0.4, 1.35, 4.4], target: [0.1, 1.0, 0], fov: 40 } },
        { time: 3, ease: "power2.out", value: { position: [-1.3, 2.0, 7.6], target: [0, 1.0, 0], fov: 48 } },
      ],
    },
    {
      kind: "caption",
      keys: [
        { time: 0.1, value: { end: 2.7, speaker: "Watcher", text: "You slip beyond the fog, leaving the unanswered watch behind." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.1, value: { end: 2.7, speaker: "守夜人", text: "你隐入夜雾深处，将未解的守望留在身后。" } },
          ],
        },
      },
    },
  ],
});
