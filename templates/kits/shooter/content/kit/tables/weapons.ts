import { file } from "@origingame/engine/author";

export default file.table({
  record: "WeaponRow",
  rows: [
    {
      id: "pulse-rifle",
      values: {
        nameKey: "kit.shooter.weapon.pulse",
        mode: "auto",
        damage: 1,
        fireTicks: 10,
        speed: 22,
        magazine: 24,
        reserve: 96,
        reloadTicks: 54,
        range: 26,
        hitscan: false,
        recoil: 0.08,
      },
    },
    {
      id: "rail-carbine",
      values: {
        nameKey: "kit.shooter.weapon.rail",
        mode: "single",
        damage: 2,
        fireTicks: 20,
        speed: 0,
        magazine: 8,
        reserve: 32,
        reloadTicks: 64,
        range: 30,
        hitscan: true,
        recoil: 0.16,
      },
    },
  ],
});
