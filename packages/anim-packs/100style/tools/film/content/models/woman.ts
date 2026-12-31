import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "cloth", input: { kind: "material", desc: { color: [0.45, 0.08, 0.05], roughness: 0.8 } } },
  { name: "woman", input: { kind: "human", desc: { height: 1.6, sex: 1, suit: { sleeves: 0.3 }, materials: { suit: "cloth" } } } },
] } });
