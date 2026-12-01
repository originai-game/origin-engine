import { file } from "@origingame/engine/author";

export default file.table({
  record: "RelicRow",
  rows: [
    {
      id: "amber-shard",
      values: {
        nameKey: "kit.openworld.relic.amber",
        icon: "gem",
        rarity: "rare",
        maxStack: 4,
        points: 150,
      },
    },
    {
      id: "moss-sigil",
      values: {
        nameKey: "kit.openworld.relic.moss",
        icon: "leaf",
        rarity: "uncommon",
        maxStack: 4,
        points: 150,
      },
    },
    {
      id: "starlight-core",
      values: {
        nameKey: "kit.openworld.relic.starlight",
        icon: "star",
        rarity: "epic",
        maxStack: 4,
        points: 200,
      },
    },
  ],
});
