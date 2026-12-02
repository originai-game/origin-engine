import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 5.5,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/ending") } }] },
    {
      kind: "caption",
      keys: [
        { time: 0.3, value: { end: 4.9, speaker: "Keeper", text: "The wax seal breaks open. Under the golden dawn lantern, the truth comes home." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.3, value: { end: 4.9, speaker: "掌灯人", text: "蜡封应声开启。金色晨光与灯火之下，尘封的真相终于归位。" } },
          ],
        },
      },
    },
  ],
});
