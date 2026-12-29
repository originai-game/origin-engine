import { file } from "@origingame/engine/author";

// A trestle table in an inn, laid for two and lit by a candle: five props in
// one model. What each is made of, how worn it is and which one of its kind it
// is are numbers; the rest is the generator's. og.procgen.prop answers the same
// desc of the table with its height, its colliders and where people sit.
const top = 0.76;
const at = (x: number, z: number, y = top) => ({ position: [x, y, z] as [number, number, number] });

export default file.model({ kind: "geometry", desc: { items: [
  { name: "table", input: { kind: "prop", desc: { kind: "table", make: "rustic", seed: 5, wear: 0.7, size: { x: 1.9, y: top, z: 0.8 }, legs: { shape: "trestle" } } } },
  { name: "candle", input: { kind: "prop", desc: { kind: "candlestick", make: "rustic", transform: at(0.05, 0) } } },
  { name: "plate", input: { kind: "prop", desc: { kind: "plate", make: "rustic", seed: 2, transform: at(-0.45, 0.18) } } },
  { name: "mug", input: { kind: "prop", desc: { kind: "mug", make: "country", seed: 3, transform: at(-0.2, 0.22) } } },
  { name: "jug", input: { kind: "prop", desc: { kind: "jug", make: "country", seed: 9, transform: at(0.4, -0.12) } } },
] } });
