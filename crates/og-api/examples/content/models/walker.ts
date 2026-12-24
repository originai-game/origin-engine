import { file } from "@origingame/engine/author";

// A person by height, build and girths, skinned to a skeleton on the
// humanoid bone names: og.anim.retarget plays any humanoid clip on her, and
// og.Blendshapes moves her face by the names og.load.animation answers. Her
// skin is painted for her alone, bare arms and hands too; another seed places
// other marks.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "skin", input: { kind: "material", desc: { subsurface: 0.6, subsurfaceRadius: [0.0022, 0.0009, 0.0005] } } },
  { name: "eye", input: { kind: "material", desc: { color: [0.6, 0.58, 0.56], roughness: 0.3, clearcoat: 1, clearcoatRoughness: 0.03 } } },
  { name: "enamel", input: { kind: "material", desc: { color: [0.75, 0.7, 0.6], roughness: 0.25 } } },
  { name: "flesh", input: { kind: "material", desc: { color: [0.45, 0.13, 0.12], roughness: 0.35 } } },
  { name: "lash", input: { kind: "material", desc: { color: [0.012, 0.009, 0.008], roughness: 0.45 } } },
  { name: "cloth", input: { kind: "material", desc: { color: [0.03, 0.04, 0.06], roughness: 0.8 } } },
  { name: "walker", input: { kind: "human", desc: {
    height: 1.68, sex: 1, weight: -0.4, girths: { bust: 0.88, waist: 0.7, hip: 0.94, thigh: 0.54 },
    skin: { tone: 0.35, flush: 0.4, freckles: 0.2, moles: 3, hair: [0.03, 0.017, 0.01], seed: 7 },
    suit: { sleeves: 0.3 },
    materials: { skin: "skin", eyes: "eye", teeth: "enamel", gums: "flesh", tongue: "flesh", lashes: "lash", suit: "cloth" },
  } } },
] } });
