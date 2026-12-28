import { file } from "@origingame/engine/author";

// A persimmon in a yard, its leaves nearly gone and its fruit still hanging.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "persimmon", input: { kind: "plant", desc: { kind: "oak", seed: 52, variants: 2, trunk: { length: 4.6, radius: 0.12 }, loss: { broken: 0.05 }, leaves: { count: 3, color: [0.24, 0.12, 0.022], color2: [0.17, 0.05, 0.014] }, flowers: { share: 0.55, count: 2, petals: 9, size: 0.055, width: 0.9, cup: 88, color: [0.75, 0.17, 0.012], color2: [0.6, 0.1, 0.01], centerColor: [0.5, 0.1, 0.01] } } } },
] } });
