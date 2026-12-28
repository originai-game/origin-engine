import { file } from "@origingame/engine/author";

// A spruce dead on its feet: needles gone, limbs broken, its top snapped. It lies as a fallen trunk too.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "spruce-dead", input: { kind: "plant", desc: { kind: "spruce", seed: 5, stand: 5, variants: 2, moss: 0.55, bark: { pattern: "plates", plateLength: 3.6, color: [0.19, 0.17, 0.15], roughness: 0.95, lichen: 0.45 }, loss: { dead: 1, broken: 0.5, top: 0.3 } } } },
] } });
