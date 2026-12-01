import { file, ref } from "@origingame/engine/author";

// Live courtyard scene with inspectable plinth clue, choice hotspot, and QTE prompt.
export default file.timeline({
  duration: 4,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/courtyard") } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [0.2, 1.85, 7.2], target: [0.1, 0.95, 0], fov: 45 } },
        { time: 3.4, ease: "power2.inOut", value: { position: [1.25, 1.35, 4.1], target: [0.3, 0.95, 0.1], fov: 38 } },
      ],
    },
    {
      kind: "caption",
      keys: [
        { time: 0.1, value: { end: 1.6, speaker: "Keeper", text: "You crossed into the courtyard. Speak before the flame dies." } },
        { time: 1.7, value: { end: 3.1, speaker: "Keeper", text: "Seize the lantern, present the seal, or fade into the fog." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.1, value: { end: 1.6, speaker: "掌灯人", text: "你踏入了庭院。趁灯火未熄，做出决断。" } },
            { time: 1.7, value: { end: 3.1, speaker: "掌灯人", text: "夺下提灯、出示蜡封，或隐入夜雾。" } },
          ],
        },
      },
    },
    {
      kind: "hotspot",
      keys: [
        { time: 0.2, value: { id: "plinth", kind: "inspect", shape: "circle", rect: [0.64, 0.42, 0.12, 0.2], label: "?" } },
        { time: 2.9, value: { id: "plinth", off: true } },
        { time: 0.6, value: { id: "lantern", kind: "choice", shape: "rect", rect: [0.49, 0.28, 0.14, 0.24] } },
        { time: 2.7, value: { id: "lantern", off: true } },
      ],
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
