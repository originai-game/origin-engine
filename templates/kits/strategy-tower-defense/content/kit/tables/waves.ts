import { file } from "@origingame/engine/author";

export default file.table({
  record: "WaveRow",
  rows: [
    {
      id: "wave-1",
      values: {
        nameKey: "kit.td.wave.1",
        wave: 1,
        runners: 2,
        soldiers: 3,
        tanks: 0,
        hasBoss: false,
        hpScale: 1.0,
        speedScale: 1.0,
        bountyBonus: 0,
        spawnIntervalTicks: 40,
      },
    },
    {
      id: "wave-2",
      values: {
        nameKey: "kit.td.wave.2",
        wave: 2,
        runners: 2,
        soldiers: 2,
        tanks: 2,
        hasBoss: false,
        hpScale: 1.25,
        speedScale: 1.05,
        bountyBonus: 4,
        spawnIntervalTicks: 38,
      },
    },
    {
      id: "wave-3",
      values: {
        nameKey: "kit.td.wave.3",
        wave: 3,
        runners: 2,
        soldiers: 1,
        tanks: 2,
        hasBoss: true,
        hpScale: 1.45,
        speedScale: 1.06,
        bountyBonus: 8,
        spawnIntervalTicks: 40,
      },
    },
  ],
});
