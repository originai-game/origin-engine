import { file } from "@origingame/engine/author";

// A sallow: the grey-green bush that leans over the water.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "sallow", input: { kind: "plant", desc: { kind: "shrub", seed: 15, flowers: { share: 0 }, trunk: { length: 1.5 }, leaves: { size: 0.075, width: 0.34, color: [0.055, 0.085, 0.03], color2: [0.1, 0.125, 0.05] } } } },
] } });
