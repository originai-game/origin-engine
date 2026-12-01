import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 3,
  tracks: [
    { kind: "video", keys: [{ time: 0, value: { video: ref("base/clips/opening") } }] },
    {
      kind: "caption",
      keys: [
        { time: 0.1, value: { end: 2.7, speaker: "Watcher", text: "The archway falls silent. Until dawn, the lantern watch stays yours." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.1, value: { end: 2.7, speaker: "守夜人", text: "石拱归于寂静。天明之前，提灯守望由你承接。" } },
          ],
        },
      },
    },
  ],
});
