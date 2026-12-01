import { og, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";

export interface CardSlotView {
  readonly id: string;
  readonly handIndex: number;
  readonly keyHint: string;
  readonly nameKey: string;
  readonly textKey: string;
  readonly icon: string;
  readonly type: string;
  readonly typeKey: string;
  readonly rarity: string;
  readonly cost: number;
  readonly playable: boolean;
}

export interface CardRewardOfferView {
  readonly id: string;
  readonly offerIndex: number;
  readonly keyHint: string;
  readonly nameKey: string;
  readonly textKey: string;
  readonly icon: string;
  readonly type: string;
  readonly typeKey: string;
  readonly rarity: string;
  readonly cost: number;
}

export interface StatusBadgeView {
  readonly id: string;
  readonly icon: string;
  readonly labelKey: string;
  readonly stacks: number;
  readonly tone: "harm" | "boon";
}

export interface CardHudState {
  readonly encounter: number;
  readonly encounterCount: number;
  readonly turn: number;
  readonly phase: "combat" | "reward" | "ended";
  readonly heroHp: number;
  readonly heroMaxHp: number;
  readonly heroBlock: number;
  readonly heroStatuses: readonly StatusBadgeView[];
  readonly enemyNameKey: string;
  readonly enemyHp: number;
  readonly enemyMaxHp: number;
  readonly enemyBlock: number;
  readonly enemyStatuses: readonly StatusBadgeView[];
  readonly intentKind: "attack" | "defend" | "venom" | "buff";
  readonly intentKey: string;
  readonly intentValue: number;
  readonly intentIcon: string;
  readonly energy: number;
  readonly maxEnergy: number;
  readonly drawCount: number;
  readonly discardCount: number;
  readonly deckCount: number;
  readonly selectedCard: string;
  readonly hand: readonly CardSlotView[];
  readonly rewardOffers: readonly CardRewardOfferView[];
  readonly hits: readonly DamageHit[];
}

export const cardHud = (world: World) =>
  og.ui.scope(world, "kit").writable<CardHudState>("card", {
    encounter: 1,
    encounterCount: 3,
    turn: 1,
    phase: "combat",
    heroHp: 40,
    heroMaxHp: 40,
    heroBlock: 0,
    heroStatuses: [],
    enemyNameKey: "kit.card.enemy.sentinel",
    enemyHp: 24,
    enemyMaxHp: 24,
    enemyBlock: 0,
    enemyStatuses: [],
    intentKind: "attack",
    intentKey: "kit.card.intent.attack",
    intentValue: 6,
    intentIcon: "sword",
    energy: 3,
    maxEnergy: 3,
    drawCount: 3,
    discardCount: 0,
    deckCount: 8,
    selectedCard: "",
    hand: [],
    rewardOffers: [],
    hits: [],
  });
