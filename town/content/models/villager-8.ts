import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { conform: "off", items: [
  { name: "flesh", input: { kind: "material", desc: { subsurface: 0.6 } } },
  { name: "wool", input: { kind: "material", desc: { color: [0.4,0.22,0.06], roughness: 0.92, normalMap: "assets/weave/normal.png" } } },
  { name: "twill", input: { kind: "material", desc: { color: [0.05,0.05,0.05], roughness: 0.9 } } },
  { name: "leather", input: { kind: "material", desc: { color: [0.035, 0.025, 0.02], roughness: 0.45 } } },
  { name: "person", input: { kind: "human", desc: { height: 1.80, sex: -0.67, weight: -0.00, features: { seed: 45 }, hair: {}, skin: { tone: 0.75, age: 0.15, hair: [0.2,0.12,0.05], seed: 10 }, materials: { skin: "flesh" }, wear: [
    { name: "shoes", input: { kind: "shoes", desc: { laces: 0, collar: 0.5 } }, materials: { upper: "leather", sole: "leather" } },
    { name: "trousers", input: { kind: "bottom", desc: {} }, materials: { cloth: "twill" } },
    { name: "top", input: { kind: "top", desc: { length:1,sleeve:0.97,chest:0.2,hem:0.28,cuff:0.65,cuffBand:0.03,hang:0.95 } }, materials: { cloth: "wool" } },
  ] } } },
] } });
