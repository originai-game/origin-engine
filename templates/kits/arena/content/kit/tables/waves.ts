import { file } from "@origingame/engine/author";

export default file.table({
  record: "WaveRow",
  rows: [
    {
      id: "wave-1",
      values: {
        nameKey: "kit.arena.wave.vanguard",
        wave: 1,
        count: 2,
        hp: 3,
        speed: 2.35,
        damage: 1,
        telegraphTicks: 30,
        attackRange: 1.5,
        scoreBonus: 150,
      },
    },
    {
      id: "wave-2",
      values: {
        nameKey: "kit.arena.wave.champions",
        wave: 2,
        count: 2,
        hp: 4,
        speed: 2.65,
        damage: 1,
        telegraphTicks: 26,
        attackRange: 1.55,
        scoreBonus: 250,
      },
    },
    {
      id: "wave-3",
      values: {
        nameKey: "kit.arena.wave.imperators",
        wave: 3,
        count: 3,
        hp: 5,
        speed: 2.8,
        damage: 2,
        telegraphTicks: 24,
        attackRange: 1.6,
        scoreBonus: 400,
      },
    },
  ],
});
