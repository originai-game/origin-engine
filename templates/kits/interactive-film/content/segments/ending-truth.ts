import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 3,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/ending") } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [-0.8, 1.65, 6.2], target: [0.4, 1.0, 0.1], fov: 44 } },
        { time: 3, ease: "power2.inOut", value: { position: [0.5, 1.32, 3.5], target: [0.55, 1.12, 0.2], fov: 35 } },
      ],
    },
    {
      kind: "caption",
      keys: [
        { time: 0.1, value: { end: 2.7, speaker: "Keeper", text: "The wax seal breaks open. Under the golden lantern, the truth comes home." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.1, value: { end: 2.7, speaker: "掌灯人", text: "蜡封开启。金色灯火之下，尘封的真相终于归位。" } },
          ],
        },
      },
    },
  ],
});
