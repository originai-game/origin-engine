import { file } from "@origingame/engine/author";

// Mountain tree daisy: a round bush twice a man's height across, its leathery leaves
// grey-green and set so close on many stems from the ground that nothing shows through.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.4, 0.15, 0.05] }, items: [
  { name: "olearia", input: { kind: "plant", desc: {
    seed: 29, variants: 5, growth: "deciduous", levels: 3,
    variation: { height: 0.35, crown: 0.35, lean: 12, density: 0.4, color: 0.35 },
    bark: { color: [0.13, 0.115, 0.095], pattern: "furrowed", roughness: 0.95 },
    trunk: { length: 2.1, radius: 0.07, sections: 7, segments: 6, taper: 0.7, gnarliness: 0.2, children: 24 },
    branch1: { length: 1.9, radius: 0.55, sections: 6, segments: 4, taper: 0.65, gnarliness: 0.2, children: 11, angle: 62, start: 0.02 },
    branch2: { length: 0.9, radius: 0.55, sections: 4, segments: 3, taper: 0.65, gnarliness: 0.2, children: 9, angle: 52, start: 0.1 },
    branch3: { length: 0.36, radius: 0.5, sections: 2, segments: 3, taper: 0.7, gnarliness: 0.15, angle: 48, start: 0.05 },
    leaves: { size: 0.06, width: 0.42, areaIndex: 4.2, facing: 0.5, angle: 50, color: [0.03, 0.045, 0.018], color2: [0.075, 0.088, 0.042], colorVariation: 0.5, sizeVariance: 0.4, translucency: 0.45 },
    crown: { density: 0.9, competition: 0.3 }, loss: { dead: 0.03, broken: 0.03 },
  } } },
] } });
