import { file } from "@origingame/engine/author";

// A parametric crate (model units mm, Z up): a box sized by `size`,
// its edges chamfered.
export default file["model-program"]({
  name: "crate",
  params: { size: 800 },
  ops: [
    { op: "box", name: "crate", width: "$size", depth: "$size", height: "$size" },
    { op: "chamfer", id: 0, distance: 20 },
  ],
});
