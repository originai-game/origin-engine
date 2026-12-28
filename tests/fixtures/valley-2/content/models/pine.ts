import { file } from "@origingame/engine/author";

// A pine of the dry shoulders and rock edges.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "pine", input: { kind: "plant", desc: { kind: "pine", seed: 12, stand: 6, variants: 2, moss: 0.15, bark: { pattern: "plates", plateLength: 4, color: [0.17, 0.12, 0.09], lichen: 0.2 } } } },
] } });
