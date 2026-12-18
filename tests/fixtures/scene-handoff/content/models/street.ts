import { file } from "@origingame/engine/author";

// The street's art, as the Blender handoff exports it (make-street.ts): one
// GLB of many nodes. The cook keeps every placed primitive as a part with its
// node's transform, and simplifies each into levels of detail.
export default file.import({ kind: "model", source: "assets/models/street.glb" });
