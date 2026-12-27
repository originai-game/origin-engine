// Mountain beech (Fuscospora cliffortioides): small dark evergreen leaves on
// flat tiers, a grey furrowed stem. Every form of it is written full grown,
// since the wood carries each tree's size in its scale.
type Limb = { length: number; children: number };
/** What sets one form of it apart: how it stood, what it lost, and the length of its limbs. */
export type Form = {
  seed: number; stand: number; opening: number; dead: number; broken: number; leaf: number; area: number;
  trunk: Limb & { radius: number }; branches: [Limb, Limb]; twig: number;
};

const limb = { radius: 0.55, taper: 0.62, gnarliness: 0.17 } as const;

export const beech = (name: string, f: Form) => ({
  kind: "geometry" as const,
  desc: { options: { impostor: true, lods: [1, 0.4, 0.15, 0.05] }, items: [{ name, input: { kind: "plant" as const, desc: {
    seed: f.seed, variants: 5, stand: f.stand, growth: "deciduous" as const, levels: 3,
    variation: { height: 0.2, crown: 0.28, lean: 6, density: 0.55, color: 0.3 },
    bark: { color: [0.085, 0.085, 0.075] as [number, number, number], pattern: "furrowed" as const, roughness: 0.95 },
    trunk: { ...f.trunk, sections: 10, segments: 10, taper: 0.62, gnarliness: 0.08 },
    branch1: { ...limb, ...f.branches[0], sections: 7, segments: 6, angle: 60, start: 0.3 },
    branch2: { ...limb, ...f.branches[1], sections: 5, segments: 4, angle: 52, start: 0.18 },
    branch3: { ...limb, length: f.twig, sections: 2, segments: 3, gnarliness: 0.1, angle: 46, start: 0.05 },
    leaves: { size: f.leaf, width: 0.68, areaIndex: f.area, facing: 0.8, angle: 52, color: [0.017, 0.036, 0.006] as [number, number, number], color2: [0.038, 0.058, 0.01] as [number, number, number], sizeVariance: 0.35, translucency: 0.5 },
    crown: { density: 0.5, competition: 0.7 },
    veteran: { opening: f.opening, snags: f.opening > 0 ? 0.4 : 0 },
    loss: { dead: f.dead, broken: f.broken },
  } } }] },
});
