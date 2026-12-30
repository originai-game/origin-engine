import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { conform: "off", items: [
  { name: "flesh", input: { kind: "material", desc: { subsurface: 0.6 } } },
  { name: "wool", input: { kind: "material", desc: { color: [0.26,0.16,0.08], roughness: 0.92, normalMap: "assets/weave/normal.png" } } },
  { name: "twill", input: { kind: "material", desc: { color: [0.06,0.07,0.1], roughness: 0.9 } } },
  { name: "leather", input: { kind: "material", desc: { color: [0.035, 0.025, 0.02], roughness: 0.45 } } },
  { name: "person", input: { kind: "human", desc: { height: 1.75, sex: -0.56, weight: -0.21, features: { seed: 39 }, hair: {}, skin: { tone: 0.1, age: 0.8, hair: [0.45,0.43,0.41], seed: 8 }, materials: { skin: "flesh" }, wear: [
    { name: "shoes", input: { kind: "shoes", desc: { laces: 0, collar: 0.5 } }, materials: { upper: "leather", sole: "leather" } },
    { name: "trousers", input: { kind: "bottom", desc: {} }, materials: { cloth: "twill" } },
    { name: "top", input: { kind: "top", desc: { length:0.53,sleeve:0.97,chest:0.13,hem:0.12,cuff:0.45,cuffBand:0.03,hemBand:0.03 } }, materials: { cloth: "wool" } },
  ] } } },
] } });
