import { file } from "@origingame/engine/author";

// A blow the knight takes: held as `blow` is (`heavy`: longer), the view jolted and reddened.
export default file.vfx({
  duration: 0.32,
  params: [{ name: "swing", default: 1 }, { name: "heavy", default: 0 }],
  elements: [
    { life: 0.05, when: "swing", node: { kind: "hit-stop" } },
    { life: 5 / 60, when: "heavy", node: { kind: "hit-stop" } },
    { node: { kind: "shake", trauma: 0.3 } },
    { life: 0.32, node: { kind: "screen", color: [0.48, 0.03, 0.02], flash: { kind: "curve", keys: [[0, 0.11], [1, 0]] } } },
  ],
});
