import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 5.5,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/escape") } }] },
    {
      kind: "caption",
      keys: [
        { time: 0.3, value: { end: 4.9, speaker: "Watcher", text: "You slip beyond the cold mist, leaving the unanswered watch behind." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.3, value: { end: 4.9, speaker: "守夜人", text: "你隐入清冷夜雾深处，将未解的守望留在身后。" } },
          ],
        },
      },
    },
  ],
});
