import { file } from "@origingame/engine/author";

export default file.table({
  record: "RelicRow",
  rows: [
    {
      id: "amber-shard",
      values: {
        nameKey: "kit.openworld.relic.amber",
        buffKey: "kit.openworld.buff.amber",
        icon: "gem",
        rarity: "rare",
        maxStack: 4,
        points: 150,
        speedBonus: 0.9,
        staminaRegenBonus: 14,
        maxHealthBonus: 0,
        pulseRangeBonus: 0,
        pulseDamageBonus: 0,
      },
    },
    {
      id: "moss-sigil",
      values: {
        nameKey: "kit.openworld.relic.moss",
        buffKey: "kit.openworld.buff.moss",
        icon: "leaf",
        rarity: "uncommon",
        maxStack: 4,
        points: 150,
        speedBonus: 0,
        staminaRegenBonus: 0,
        maxHealthBonus: 2,
        pulseRangeBonus: 0,
        pulseDamageBonus: 0,
      },
    },
    {
      id: "starlight-core",
      values: {
        nameKey: "kit.openworld.relic.starlight",
        buffKey: "kit.openworld.buff.starlight",
        icon: "star",
        rarity: "epic",
        maxStack: 4,
        points: 200,
        speedBonus: 0,
        staminaRegenBonus: 0,
        maxHealthBonus: 0,
        pulseRangeBonus: 1.8,
        pulseDamageBonus: 1,
      },
    },
  ],
});
