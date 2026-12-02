import { og, type World } from "@origingame/engine";
import type { FloatingNumber } from "./kit-support.ts";

export interface CardSlotView {
  readonly id: string;
  readonly handIndex: number;
  readonly keyHint: string;
  readonly nameKey: string;
  readonly textKey: string;
  readonly effectiveDamage: number;
  readonly icon: string;
  readonly type: string;
  readonly typeKey: string;
  readonly rarity: string;
  readonly cost: number;
  readonly playable: boolean;
  readonly reasonKey: string;
  readonly at: number;
}

export interface CardRewardOfferView {
  readonly id: string;
  readonly offerIndex: number;
  readonly keyHint: string;
  readonly nameKey: string;
  readonly textKey: string;
  readonly effectiveDamage: number;
  readonly icon: string;
  readonly type: string;
  readonly typeKey: string;
  readonly rarity: string;
  readonly cost: number;
}

export interface CampfireOfferView {
  readonly id: string;
  readonly offerIndex: number;
  readonly keyHint: string;
  readonly nameKey: string;
  readonly textKey: string;
  readonly typeKey: string;
  readonly icon: string;
  readonly rarity: string;
}

export interface PileEntryView {
  readonly id: string;
  readonly nameKey: string;
  readonly cost: string;
  readonly type: string;
  readonly rarity: string;
  readonly copies: number;
}

export interface StatusBadgeView {
  readonly id: string;
  readonly icon: string;
  readonly labelKey: string;
  readonly stacks: number;
  readonly tone: "harm" | "boon";
}

export interface EnemySlotView {
  readonly id: string;
  readonly slotIndex: number;
  readonly nameKey: string;
  readonly hp: number;
  readonly maxHp: number;
  readonly block: number;
  readonly alive: boolean;
  readonly targeted: boolean;
  readonly intentKind: "attack" | "defend" | "venom" | "buff" | "hex";
  readonly intentKey: string;
  readonly intentValue: number;
  readonly intentIcon: string;
  readonly statuses: readonly StatusBadgeView[];
}

export interface CardHudState {
  readonly encounter: number;
  readonly encounterCount: number;
  readonly turn: number;
  readonly phase: "combat" | "reward" | "campfire" | "ended";
  readonly enemyTurn: boolean;
  readonly heroHp: number;
  readonly heroMaxHp: number;
  readonly heroBlock: number;
  readonly heroStrength: number;
  readonly heroStatuses: readonly StatusBadgeView[];
  readonly relicNameKey: string;
  readonly relicIcon: string;
  readonly enemies: readonly EnemySlotView[];
  readonly targetEnemy: number;
  readonly energy: number;
  readonly maxEnergy: number;
  readonly drawCount: number;
  readonly discardCount: number;
  readonly exhaustCount: number;
  readonly deckCount: number;
  readonly selectedCard: string;
  readonly hand: readonly CardSlotView[];
  readonly rewardOffers: readonly CardRewardOfferView[];
  readonly campfireOffers: readonly CampfireOfferView[];
  readonly openPile: "" | "draw" | "discard" | "exhaust";
  readonly pileEntries: readonly PileEntryView[];
}

export const cardHits = (world: World) =>
  og.ui.scope(world, "kit").writable<readonly FloatingNumber[]>("cardHits", []);

export const cardHud = (world: World) =>
  og.ui.scope(world, "kit").writable<CardHudState>("card", {
    encounter: 1,
    encounterCount: 3,
    turn: 1,
    phase: "combat",
    enemyTurn: false,
    heroHp: 40,
    heroMaxHp: 40,
    heroBlock: 0,
    heroStrength: 0,
    heroStatuses: [],
    relicNameKey: "",
    relicIcon: "",
    enemies: [],
    targetEnemy: 0,
    energy: 3,
    maxEnergy: 3,
    drawCount: 5,
    discardCount: 0,
    exhaustCount: 0,
    deckCount: 10,
    selectedCard: "",
    hand: [],
    rewardOffers: [],
    campfireOffers: [],
    openPile: "",
    pileEntries: [],
  });
