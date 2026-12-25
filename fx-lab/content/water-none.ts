import { file } from "@origingame/engine/author";

// Nothing over the same water: what the others are timed against.
export default file.vfx({ duration: 1.6, elements: [{ life: 0.1, node: { kind: "glow", size: 0 } }] });
