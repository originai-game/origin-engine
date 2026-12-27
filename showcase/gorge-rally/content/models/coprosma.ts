import { file } from "@origingame/engine/author";

// Mountain coprosma: a tangle of thin grey stems in tiny dark leaves, to a man's waist.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.4, 0.12] }, items: [
  { name: "coprosma", input: { kind: "plant", desc: {
    seed: 5, variants: 4, growth: "deciduous", levels: 2,
    variation: { height: 0.3, crown: 0.35, lean: 10, density: 0.5, color: 0.35 },
    bark: { color: [0.12, 0.11, 0.095], pattern: "furrowed", roughness: 0.95 },
    trunk: { length: 0.75, radius: 0.022, sections: 5, segments: 5, taper: 0.7, gnarliness: 0.25, children: 22 },
    branch1: { length: 0.75, radius: 0.5, sections: 5, segments: 3, taper: 0.7, gnarliness: 0.3, children: 12, angle: 58, start: 0.02 },
    branch2: { length: 0.32, radius: 0.5, sections: 3, segments: 3, taper: 0.7, gnarliness: 0.25, angle: 62, start: 0.1 },
    leaves: { size: 0.026, width: 0.6, areaIndex: 2.6, facing: 0.5, angle: 55, color: [0.02, 0.036, 0.008], color2: [0.05, 0.058, 0.014], sizeVariance: 0.4, translucency: 0.45 },
  } } },
] } });
