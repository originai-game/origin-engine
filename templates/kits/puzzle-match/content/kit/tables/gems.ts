import { file } from "@origingame/engine/author";

export default file.table({
  record: "GemRow",
  rows: [
    {
      id: "ruby",
      values: {
        nameKey: "kit.puzzle.gem.ruby",
        prefab: "base/kit/gem-ruby",
        shape: "prism",
        baseScore: 50,
        specialKind: "row",
        specialBonus: 150,
        colorR: 0.94,
        colorG: 0.16,
        colorB: 0.25,
      },
    },
    {
      id: "sapphire",
      values: {
        nameKey: "kit.puzzle.gem.sapphire",
        prefab: "base/kit/gem-sapphire",
        shape: "cube",
        baseScore: 55,
        specialKind: "col",
        specialBonus: 160,
        colorR: 0.16,
        colorG: 0.48,
        colorB: 0.96,
      },
    },
    {
      id: "emerald",
      values: {
        nameKey: "kit.puzzle.gem.emerald",
        prefab: "base/kit/gem-emerald",
        shape: "diamond",
        baseScore: 60,
        specialKind: "row",
        specialBonus: 170,
        colorR: 0.12,
        colorG: 0.80,
        colorB: 0.40,
      },
    },
    {
      id: "amber",
      values: {
        nameKey: "kit.puzzle.gem.amber",
        prefab: "base/kit/gem-amber",
        shape: "octahedron",
        baseScore: 65,
        specialKind: "col",
        specialBonus: 180,
        colorR: 0.98,
        colorG: 0.70,
        colorB: 0.12,
      },
    },
    {
      id: "amethyst",
      values: {
        nameKey: "kit.puzzle.gem.amethyst",
        prefab: "base/kit/gem-amethyst",
        shape: "cylinder",
        baseScore: 70,
        specialKind: "cross",
        specialBonus: 220,
        colorR: 0.70,
        colorG: 0.26,
        colorB: 0.94,
      },
    },
  ],
});
