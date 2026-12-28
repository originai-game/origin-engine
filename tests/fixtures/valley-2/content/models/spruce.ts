import { file } from "@origingame/engine/author";

// The valley's own tree: a spruce that grew up among others, mossy at the foot.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "spruce", input: { kind: "plant", desc: { kind: "spruce", seed: 3, variants: 3, stand: 5, moss: 0.35, bark: { pattern: "plates", plateLength: 3.6, color: [0.115, 0.09, 0.072], roughness: 0.95, lichen: 0.1 }, roots: { count: 6, reach: 1.1, bare: 0.4 }, variation: { height: 0.22, crown: 0.2, lean: 3, density: 0.35, color: 0.3 } } } },
] } });
