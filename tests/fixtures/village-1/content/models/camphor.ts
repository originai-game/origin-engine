import { file } from "@origingame/engine/author";

// The old camphor at the village gate, wide, rooted over the ground, moss on its limbs.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "camphor", input: { kind: "plant", desc: {
    kind: "oak", seed: 44, variants: 1, stand: 0, moss: 0.45, roots: { count: 9, reach: 2.4, bare: 0.6 }, veteran: { opening: 0.2, snags: 0.2, snagLength: 0.8 },
    leaves: { color: [0.04, 0.075, 0.012], color2: [0.085, 0.11, 0.018] },
  } } },
] } });
