import { defineComponent, str, u32 } from "@origingame/engine/schema";

export const CardRow = defineComponent("CardRow", {
  nameKey: str(48),
  textKey: str(48),
  icon: str(24),
  cardType: str(16),
  rarity: str(16),
  cost: u32(1),
  damage: u32(0),
  block: u32(0),
  heal: u32(0),
  draw: u32(0),
  energyGain: u32(0),
  statusKind: str(16),
  statusStacks: u32(0),
  aoe: u32(0),
  exhaust: u32(0),
  starterCount: u32(0),
  rewardPool: u32(0),
});
