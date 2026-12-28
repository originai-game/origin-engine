import { file, ref } from "@origingame/engine/author";

// A person by height, build and girths, skinned to a skeleton on the
// humanoid bone names: og.anim.retarget plays any humanoid clip on her, and
// og.Blendshapes moves her face by the names og.load.animation answers. Her
// skin is painted for her alone, bare hands too; another seed places other
// marks. Her clothes are cut to her body and bend with it: they do not
// crease, so a jersey and close trousers suit them better than a wide coat.
type Rgb = [number, number, number];
const cloth = (color: Rgb) => ({ kind: "material" as const, desc: { surface: ref("base/textures/weave"), color } });
const plain = (color: Rgb, roughness: number) => ({ kind: "material" as const, desc: { color, roughness } });

export default file.model({ kind: "geometry", desc: { items: [
  { name: "skin", input: { kind: "material", desc: { subsurface: 0.6, subsurfaceRadius: [0.0022, 0.0009, 0.0005] } } },
  { name: "eye", input: { kind: "material", desc: { map: "assets/textures/eye.png", irisRadius: 0.165, irisDepth: 0.35, roughness: 0.3, clearcoat: 1, clearcoatRoughness: 0.03 } } },
  { name: "enamel", input: plain([0.75, 0.7, 0.6], 0.25) },
  { name: "flesh", input: plain([0.45, 0.13, 0.12], 0.35) },
  { name: "lash", input: plain([0.012, 0.009, 0.008], 0.45) },
  { name: "jersey", input: cloth([0.42, 0.13, 0.07]) },
  { name: "rib", input: cloth([0.27, 0.08, 0.045]) },
  { name: "wool", input: cloth([0.12, 0.13, 0.16]) },
  { name: "leather", input: plain([0.07, 0.035, 0.018], 0.5) },
  { name: "sole", input: plain([0.03, 0.022, 0.016], 0.8) },
  { name: "walker", input: { kind: "human", desc: {
    height: 1.68, sex: 1, weight: -0.4, girths: { bust: 0.88, waist: 0.7, hip: 0.94, thigh: 0.54 },
    skin: { tone: 0.35, flush: 0.4, freckles: 0.2, moles: 3, hair: [0.03, 0.017, 0.01], seed: 7 },
    hair: { length: 0.08, sides: 0.7, part: 0.4 },
    suit: { sleeves: 0.2 },
    wear: [
      { name: "trousers", input: { kind: "bottom", desc: { rise: 0.8, knee: 0.2, hem: 0.45 } }, materials: { cloth: "wool", trim: "wool" }, thickness: 0.002, tile: 0.07 },
      { name: "jersey", input: { kind: "top", desc: { length: 0.6, sleeve: 0.95, chest: 0.08, hem: 0.05, cuff: 0.15, hang: 0.5, hemBand: 0.05, cuffBand: 0.05 } }, materials: { cloth: "jersey", trim: "rib" }, thickness: 0.002, tile: 0.04 },
      { name: "shoes", input: { kind: "shoes", desc: { collar: 0.4 } }, materials: { upper: "leather", trim: "leather", sole: "sole", laces: "sole" } },
    ],
    materials: { skin: "skin", eyes: "eye", teeth: "enamel", gums: "flesh", tongue: "flesh", lashes: "lash", suit: "jersey" },
  } } },
] } });
