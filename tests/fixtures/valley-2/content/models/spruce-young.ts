import { file } from "@origingame/engine/author";

// A young spruce, boughs down to the ground.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "spruce-young", input: { kind: "plant", desc: { kind: "spruce", seed: 8, variants: 2, trunk: { length: 5.5, radius: 0.075 }, variation: { height: 0.25, crown: 0.2, lean: 3, density: 0.2, color: 0.3 } } } },
] } });
