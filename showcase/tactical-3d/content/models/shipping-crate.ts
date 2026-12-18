import { file } from "@origingame/engine/author";

// A 20-foot container, 6.06 x 2.59 x 2.44 m in its own metres: long axis X, doors at +X, origin
// at the centre of its floor.
export default file.import({ kind: "model", source: "assets/models/shipping-crate.glb", streamTextures: true });
