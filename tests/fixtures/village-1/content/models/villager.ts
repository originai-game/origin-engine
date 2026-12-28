import { file, ref } from "@origingame/engine/author";
import { walkClip } from "../../lib/gait.ts";

// A farmer of about sixty: lean, sunburnt, short grey hair, an indigo jacket
// gone pale with washing over dark trousers, cloth shoes.
type Rgb = [number, number, number];
const cloth = (color: Rgb) => ({ kind: "material" as const, desc: { surface: ref("base/textures/weave"), color } });
const plain = (color: Rgb, roughness: number) => ({ kind: "material" as const, desc: { color, roughness } });

export default file.model({ kind: "geometry", desc: { options: { animation: { clips: [walkClip([0, 0.898, 0.013])] } }, items: [
  { name: "skin", input: { kind: "material", desc: { subsurface: 0.6, subsurfaceRadius: [0.0022, 0.0009, 0.0005] } } },
  { name: "eye", input: { kind: "material", desc: { map: "assets/textures/eye.png", irisRadius: 0.165, irisDepth: 0.35, roughness: 0.3, clearcoat: 1, clearcoatRoughness: 0.03 } } },
  { name: "enamel", input: plain([0.65, 0.58, 0.45], 0.3) },
  { name: "flesh", input: plain([0.4, 0.13, 0.12], 0.35) },
  { name: "lash", input: plain([0.012, 0.009, 0.008], 0.45) },
  { name: "indigo", input: cloth([0.075, 0.115, 0.21]) },
  { name: "indigo-trim", input: cloth([0.05, 0.075, 0.14]) },
  { name: "undershirt", input: cloth([0.55, 0.53, 0.48]) },
  { name: "dark", input: cloth([0.06, 0.06, 0.065]) },
  { name: "shoe", input: plain([0.055, 0.06, 0.035], 0.85) },
  { name: "sole", input: plain([0.25, 0.22, 0.17], 0.8) },
  { name: "villager", input: { kind: "human", desc: {
    height: 1.67, sex: -1, weight: -0.45, features: { seed: 17, strength: 0.8 },
    skin: { tone: 0.5, undertone: 0.45, flush: 0.4, moles: 6, age: 0.85, beard: 0.35, hair: [0.2, 0.19, 0.18], seed: 23 },
    hair: { length: 0.03, sides: 0.4, volume: 0.25, hairline: { temples: 0.55 } },
    suit: { sleeves: 0.3 },
    wear: [
      { name: "trousers", input: { kind: "bottom", desc: { rise: 0.8, thigh: 0.35, knee: 0.5, hem: 0.75, length: 0.9 } }, materials: { cloth: "dark", trim: "dark" }, thickness: 0.002, tile: 0.07, stiffness: 0.35 },
      { name: "jacket", input: { kind: "top", desc: { length: 1, sleeve: 0.93, chest: 0.26, hem: 0.26, cuff: 0.5, hang: 0.95, hemBand: 0.02, cuffBand: 0.03, neck: { band: 0.035, front: 0.06 } } }, materials: { cloth: "indigo", trim: "indigo-trim" }, thickness: 0.003, tile: 0.07, stiffness: 0.4 },
      { name: "shoes", input: { kind: "shoes", desc: { collar: 0.1, sole: 0.018, laces: 0 } }, materials: { upper: "shoe", trim: "shoe", sole: "sole" } },
    ],
    materials: { skin: "skin", eyes: "eye", teeth: "enamel", gums: "flesh", tongue: "flesh", lashes: "lash", suit: "undershirt" },
  } } },
] } });
