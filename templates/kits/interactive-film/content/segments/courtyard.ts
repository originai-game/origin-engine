import { file, ref } from "@origingame/engine/author";

// Live courtyard scene with inspectable plinth clue, choice hotspot, and QTE prompt.
export default file.timeline({
  duration: 9.5,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/courtyard") } }] },
    {
      kind: "caption",
      keys: [
        { time: 0.3, value: { end: 3.4, speaker: "Keeper", text: "You crossed into the courtyard. Examine the plinth before the flame dims." } },
        { time: 3.6, value: { end: 7.7, speaker: "Keeper", text: "Seize the lantern, present the wax seal, or fade into the fog." } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.3, value: { end: 3.4, speaker: "掌灯人", text: "你踏入了庭院。趁灯火未熄，细看石座上的印记。" } },
            { time: 3.6, value: { end: 7.7, speaker: "掌灯人", text: "夺下提灯、出示蜡封，还是转身隐入夜雾？" } },
          ],
        },
      },
    },
    {
      kind: "hotspot",
      keys: [
        { time: 0.4, value: { id: "plinth", kind: "inspect", shape: "circle", rect: [0.64, 0.4, 0.14, 0.22], label: "Plinth" } },
        { time: 7.8, value: { id: "plinth", off: true } },
        { time: 1.8, value: { id: "lantern", kind: "choice", shape: "rect", rect: [0.49, 0.28, 0.14, 0.24] } },
        { time: 7.9, value: { id: "lantern", off: true } },
      ],
    },
    {
      kind: "marker",
      keys: [
        { time: 1.8, value: { name: "flow.open" } },
        { time: 8.0, value: { name: "flow.lock" } },
        { time: 8.8, value: { name: "flow.cut" } },
      ],
    },
  ],
});
