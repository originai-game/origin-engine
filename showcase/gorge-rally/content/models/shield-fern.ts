import { file } from "@origingame/engine/author";

// Prickly shield fern: a shuttlecock of stiff arching fronds.
export default file.model({ kind: "geometry", desc: { options: { lods: [1, 0.4, 0.12] }, items: [
  { name: "shield-fern", input: { kind: "plant", desc: { kind: "fern", seed: 9, variants: 4, variation: { height: 0.35, crown: 0.3, lean: 12, density: 0.5, color: 0.35 } } } },
] } });
