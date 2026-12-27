import { file } from "@origingame/engine/author";

/** The wood draws each tree at its share of its full height, so what is written here is a sapling of 3.2 m, this many times as large. */
const GROWN = 4;
const m = (metres: number) => metres * GROWN;

// A mountain beech some twenty years old: a whippy stem and level tiers of twigs,
// each a flat spray of small leaves in two ranks.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.4, 0.15, 0.05] }, items: [
  { name: "bark", input: { kind: "material", desc: { map: "assets/textures/bark/tall.jpg", normalMap: "assets/textures/bark/tall-normal.jpg", normalScale: 1, roughness: 0.95 } } },
  { name: "beech-young", input: { kind: "plant", desc: {
    seed: 71, variants: 5, growth: "evergreen", levels: 3, material: "bark", bark: { pattern: "furrowed" },
    force: [0, 1, 0, 0], variation: { height: 0.3, crown: 0.3, lean: 8, density: 0.35, color: 0.3 },
    trunk: { length: m(3.2), radius: m(0.024), sections: 9, segments: 6, taper: 0.8, gnarliness: 0.09, children: 46 },
    branch1: { length: m(1.2), radius: 0.4, sections: 6, segments: 4, taper: 0.75, gnarliness: 0.07, children: 15, angle: 74, start: 0.05 },
    branch2: { length: m(0.42), radius: 0.5, sections: 4, segments: 3, taper: 0.7, gnarliness: 0.06, children: 7, angle: 50, start: 0.08 },
    branch3: { length: m(0.15), radius: 0.5, sections: 2, segments: 3, taper: 0.7, gnarliness: 0.05, angle: 46, start: 0.1 },
    leaves: { size: m(0.027), width: 0.68, areaIndex: 3.6, rows: 2, facing: 0.85, angle: 58, color: [0.013, 0.03, 0.004], color2: [0.045, 0.062, 0.009], colorVariation: 0.5, sizeVariance: 0.4, translucency: 0.88,
      outline: { teeth: 0, widest: 0.38, tip: 0.2, base: 0.25 } },
    crown: { density: 0.9, competition: 0.3 }, loss: { dead: 0.01, broken: 0.03 },
  } } },
] } });
