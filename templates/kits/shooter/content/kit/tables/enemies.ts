import { file } from "@origingame/engine/author";

export default file.table({
  record: "EnemyRow",
  rows: [
    {
      id: "raider",
      values: {
        nameKey: "kit.shooter.enemy.raider",
        health: 2,
        speed: 2.35,
        fireCooldown: 88,
        shotSpeed: 11.2,
        shotCount: 1,
        spreadRad: 0,
        points: 100,
      },
    },
    {
      id: "heavy",
      values: {
        nameKey: "kit.shooter.enemy.heavy",
        health: 5,
        speed: 1.45,
        fireCooldown: 122,
        shotSpeed: 9.4,
        shotCount: 2,
        spreadRad: 0.14,
        points: 200,
      },
    },
  ],
});
