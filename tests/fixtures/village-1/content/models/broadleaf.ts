import { file } from "@origingame/engine/author";

// The wood's evergreen oak, dark and round.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.5, 0.25, 0.12, 0.06] }, items: [
  { name: "broadleaf", input: { kind: "plant", desc: { kind: "oak", seed: 12, stand: 5, variants: 3, leaves: { size: 0.1, areaIndex: 3, color: [0.032, 0.06, 0.012], color2: [0.075, 0.09, 0.018] } } } },
] } });
