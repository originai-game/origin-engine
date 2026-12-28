import { file } from "@origingame/engine/author";

// An oak of the wood turned amber and russet by the first cold.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.5, 0.25, 0.12, 0.06] }, items: [
  { name: "amber", input: { kind: "plant", desc: { kind: "oak", seed: 31, stand: 5, variants: 3, leaves: { size: 0.1, areaIndex: 3, color: [0.19, 0.135, 0.025], color2: [0.13, 0.07, 0.016] } } } },
] } });
