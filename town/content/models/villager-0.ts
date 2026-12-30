import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { conform: "off", items: [
  { name: "flesh", input: { kind: "material", desc: { subsurface: 0.6 } } },
  { name: "wool", input: { kind: "material", desc: { color: [0.13,0.19,0.25], roughness: 0.92, normalMap: "assets/weave/normal.png" } } },
  { name: "twill", input: { kind: "material", desc: { color: [0.09,0.075,0.06], roughness: 0.9 } } },
  { name: "leather", input: { kind: "material", desc: { color: [0.035, 0.025, 0.02], roughness: 0.45 } } },
  { name: "person", input: { kind: "human", desc: { height: 1.74, sex: -0.77, weight: 0.22, features: { seed: 21 }, hair: {}, skin: { tone: 0.15, age: 0.2, hair: [0.02,0.015,0.01], seed: 2 }, materials: { skin: "flesh" }, wear: [
    { name: "shoes", input: { kind: "shoes", desc: { laces: 0, collar: 0.5 } }, materials: { upper: "leather", sole: "leather" } },
    { name: "trousers", input: { kind: "bottom", desc: {} }, materials: { cloth: "twill" } },
    { name: "top", input: { kind: "top", desc: { length:1,sleeve:0.97,chest:0.2,hem:0.28,cuff:0.65,cuffBand:0.03,hang:0.95 } }, materials: { cloth: "wool" } },
  ] } } },
] } });
