import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "cloth", input: { kind: "material", desc: { color: [0.05, 0.12, 0.35], roughness: 0.8 } } },
  { name: "man", input: { kind: "human", desc: { height: 1.85, sex: -1, suit: { sleeves: 0.3 }, materials: { suit: "cloth" } } } },
] } });
