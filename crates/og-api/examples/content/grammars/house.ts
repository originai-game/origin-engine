import { file } from "@origingame/engine/author";

// A shape grammar for a house on a lot: extrude to `height`, split the
// front into floors and window bays, and put a hipped roof on top.
export default file.grammar({
  params: { height: 7, floor: 3 },
  start: "Lot",
  rules: {
    Lot: [{ op: "extrude", depth: "height", faces: { front: "Facade", sides: "Wall", top: "Roof" } }],
    Facade: [{ op: "split", axis: "y", parts: [{ size: "repeat", length: "floor", rule: "Floor" }] }],
    Floor: [{ op: "split", axis: "x", parts: [{ size: "repeat", length: 2.5, rule: "Bay" }] }],
    Bay: [{ op: "split", axis: "x", parts: [
      { size: "fill", length: 1, rule: "Wall" },
      { size: "abs", length: 1.1, rule: "Window" },
      { size: "fill", length: 1, rule: "Wall" },
    ] }],
    Window: [{ op: "recess", depth: 0.1 }, { op: "label", label: "glass" }],
    Wall: [{ op: "label", label: "wall" }],
    Roof: [{ op: "roof", roof: { kind: "hip", angle: 30 }, overhang: 0.3, slope: "Tiles" }],
    Tiles: [{ op: "label", label: "roof" }],
  },
});
