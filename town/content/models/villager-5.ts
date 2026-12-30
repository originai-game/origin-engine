import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { conform: "off", items: [
  { name: "flesh", input: { kind: "material", desc: { subsurface: 0.6 } } },
  { name: "wool", input: { kind: "material", desc: { color: [0.45,0.42,0.36], roughness: 0.92, normalMap: "assets/weave/normal.png" } } },
  { name: "twill", input: { kind: "material", desc: { color: [0.09,0.075,0.06], roughness: 0.9 } } },
  { name: "leather", input: { kind: "material", desc: { color: [0.035, 0.025, 0.02], roughness: 0.45 } } },
  { name: "person", input: { kind: "human", desc: { height: 1.65, sex: 0.78, weight: -0.26, features: { seed: 36 }, hair: {}, skin: { tone: 0.45, age: 0.2, hair: [0.08,0.045,0.02], seed: 7 }, materials: { skin: "flesh" }, wear: [
    { name: "shoes", input: { kind: "shoes", desc: { laces: 0, collar: 0.5 } }, materials: { upper: "leather", sole: "leather" } },
    { name: "trousers", input: { kind: "bottom", desc: {} }, materials: { cloth: "twill" } },
    { name: "top", input: { kind: "top", desc: { length:0.68,sleeve:0.97,chest:0.13,hem:0.12,cuff:0.45,cuffBand:0.03,hemBand:0.03 } }, materials: { cloth: "wool" } },
  ] } } },
] } });
