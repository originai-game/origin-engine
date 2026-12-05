import { og, type World } from "@origingame/engine";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import type { FloatingNumber } from "@origingame/engine/ui/components";
import { STARTING_GOLD } from "./catalogue.ts";

export interface RpgBagItem {
  readonly id: string;
  readonly nameKey: string;
  readonly icon: string;
  readonly count: number;
  readonly rarity: string;
  readonly equipped: boolean;
  readonly fresh: boolean;
  readonly locked: boolean;
  readonly broken: boolean;
  /** The row's id in base/kit/items and what it does, for the item card. */
  readonly row: string;
  readonly kind: string;
  readonly attackBonus: number;
  readonly healthBonus: number;
  readonly healTicks: number;
}

export interface RpgQuestStep {
  readonly id: string;
  readonly textKey: string;
  readonly done: boolean;
  readonly tag: string;
}

/** One slot of the hotbar, as AbilityBar draws it (its name is a string key). */
export interface RpgSkillSlotState {
  readonly id: string;
  readonly nameKey: string;
  readonly icon: string;
  readonly action: string;
  readonly kind: "item" | "skill";
  readonly cooldown: number;
  readonly cooldownMax: number;
  readonly count: number;
  readonly unaffordable: boolean;
  readonly charges: number;
  readonly maxCharges: number;
}

export interface RpgVitalsState {
  readonly level: number;
  readonly health: number;
  readonly healthMax: number;
  readonly mana: number;
  readonly manaMax: number;
  readonly down: boolean;
}

export interface RpgTouchCooldown {
  readonly left: number;
  readonly total: number;
  readonly charges: number;
  readonly max: number;
  readonly disabled: boolean;
}

export interface RpgBuffState {
  readonly id: string;
  readonly icon: string;
  readonly nameKey: string;
  readonly stacks: number;
  readonly remaining: number;
  readonly duration: number;
  readonly expiring: boolean;
}

export interface RpgConversationReply {
  readonly id: string;
  readonly number: number;
  readonly text: string;
  readonly used: boolean;
}

export interface RpgHudState {
  readonly vitals: RpgVitalsState;
  readonly skillSlots: readonly RpgSkillSlotState[];
  readonly cleaveTouch: RpgTouchCooldown;
  readonly wardTouch: RpgTouchCooldown;
  readonly healTouch: RpgTouchCooldown;
  readonly buffs: readonly RpgBuffState[];
  readonly overheadBars: readonly OverheadBar[];
  readonly questNameKey: string;
  readonly questSteps: readonly RpgQuestStep[];
  readonly conversation: {
    readonly open: boolean;
    readonly speakerKey: string;
    readonly line: string;
    readonly replies: readonly RpgConversationReply[];
    readonly selected: string;
  };
  readonly prompt: {
    readonly visible: boolean;
    readonly entity: number;
    readonly verbKey: string;
    readonly nameKey: string;
  };
  readonly bagOpen: boolean;
  readonly bagItems: readonly RpgBagItem[];
  readonly shopOpen: boolean;
  readonly gold: number;
  /** Each offer's row as the items table has it, and how many Sable still has. */
  readonly stock: Readonly<Record<string, { readonly count: number; readonly nameKey: string; readonly icon: string; readonly rarity: string }>>;
  /** The last purchase (its row id) and a count that changes with each, for the shop's flourish. */
  readonly bought: { readonly row: string; readonly seq: number };
  readonly attack: number;
  readonly maxHealth: number;
  /** The camera's heading and the village's marks, in radians clockwise from north (-z). */
  readonly compass: { readonly heading: number; readonly pois: ReadonlyArray<{ readonly id: string; readonly bearing: number; readonly distance: number; readonly kind: string; readonly icon: string }> };
  readonly hits: readonly FloatingNumber[];
}

export function rpgHud(world: World) {
  return og.ui.scope(world, "rpg").writable<RpgHudState>("hud", {
    vitals: { level: 1, health: 6, healthMax: 6, mana: 100, manaMax: 100, down: false },
    skillSlots: [],
    cleaveTouch: { left: 0, total: 3, charges: 2, max: 2, disabled: false },
    wardTouch: { left: 0, total: 4, charges: 1, max: 1, disabled: false },
    healTouch: { left: 0, total: 0, charges: 0, max: 0, disabled: true },
    buffs: [],
    overheadBars: [],
    questNameKey: "kit.rpg.quest.title",
    questSteps: [{ id: "talk", textKey: "kit.rpg.quest.talk", done: false, tag: "" }],
    conversation: { open: false, speakerKey: "kit.rpg.healer.name", line: "", replies: [], selected: "" },
    prompt: { visible: false, entity: 0, verbKey: "kit.rpg.prompt.talk", nameKey: "kit.rpg.healer.name" },
    bagOpen: false,
    bagItems: [],
    shopOpen: false,
    gold: STARTING_GOLD,
    stock: {},
    bought: { row: "", seq: 0 },
    attack: 3,
    maxHealth: 6,
    compass: { heading: 0, pois: [] },
    hits: [],
  });
}
