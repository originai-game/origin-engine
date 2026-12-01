import { file } from "@origingame/engine/author";

export default file.table({
  record: "ArenaPickupRow",
  rows: [
    {
      id: "heal",
      values: {
        nameKey: "kit.arena.pickup.heal",
        kind: "heal",
        icon: "heart",
        maxStack: 4,
        healAmount: 1,
        attackBonus: 0,
        durationTicks: 180,
        periodTicks: 60,
      },
    },
    {
      id: "fury",
      values: {
        nameKey: "kit.arena.pickup.fury",
        kind: "fury",
        icon: "fire",
        maxStack: 4,
        healAmount: 0,
        attackBonus: 2,
        durationTicks: 420,
        periodTicks: 60,
      },
    },
  ],
});
