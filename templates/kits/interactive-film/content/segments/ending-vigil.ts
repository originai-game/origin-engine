import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 5.5,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/vigil") } }] },
    {
      kind: "caption",
      keys: [
        { time: 0.3, value: { end: 4.9, speaker: "Watcher", text: "The archway falls quiet under dusk twilight. Until first light, the lantern vigil stays yours." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.3, value: { end: 4.9, speaker: "守夜人", text: "暮色笼罩石拱。黎明之前，提灯守望由你承接。" } },
          ],
        },
      },
    },
  ],
});
