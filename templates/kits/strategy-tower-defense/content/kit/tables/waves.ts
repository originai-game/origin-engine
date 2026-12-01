import { file } from "@origingame/engine/author";

export default file.table({
  record: "WaveRow",
  rows: [
    {
      id: "wave-1",
      values: {
        nameKey: "kit.td.wave.1",
        enemyKey: "kit.td.enemy.raider",
        wave: 1,
        count: 4,
        hp: 6,
        speed: 2.8,
        bounty: 20,
        baseDamage: 2,
        spawnIntervalTicks: 42,
        boss: false,
      },
    },
    {
      id: "wave-2",
      values: {
        nameKey: "kit.td.wave.2",
        enemyKey: "kit.td.enemy.vanguard",
        wave: 2,
        count: 5,
        hp: 10,
        speed: 3.0,
        bounty: 24,
        baseDamage: 2,
        spawnIntervalTicks: 38,
        boss: false,
      },
    },
    {
      id: "wave-3",
      values: {
        nameKey: "kit.td.wave.3",
        enemyKey: "kit.td.enemy.juggernaut",
        wave: 3,
        count: 5,
        hp: 14,
        speed: 2.6,
        bounty: 32,
        baseDamage: 3,
        spawnIntervalTicks: 42,
        boss: true,
      },
    },
  ],
});
