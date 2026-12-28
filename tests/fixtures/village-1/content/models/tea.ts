import { file } from "@origingame/engine/author";

// A tea bush, clipped round and close, in white flower as it is in late autumn.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "tea", input: { kind: "plant", desc: { kind: "shrub", seed: 19, variants: 2, leaves: { color: [0.022, 0.052, 0.009], color2: [0.05, 0.085, 0.014] } } } },
] } });
