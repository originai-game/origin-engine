import { og, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import type { RpgSkillsProps } from "@origingame/engine/ui/components/rpg/skills.tsx";
import type { RpgVitalsProps } from "@origingame/engine/ui/components/rpg/vitals.tsx";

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
}

export interface RpgQuestStep {
  readonly id: string;
  readonly textKey: string;
  readonly done: boolean;
  readonly tag: string;
}

export interface RpgHudState {
  readonly vitals: RpgVitalsProps;
  readonly skills: RpgSkillsProps;
  readonly questNameKey: string;
  readonly questSteps: readonly RpgQuestStep[];
  readonly conversation: {
    readonly open: boolean;
    readonly speakerKey: string;
    readonly line: string;
  };
  readonly prompt: {
    readonly visible: boolean;
    readonly entity: number;
    readonly verbKey: string;
    readonly nameKey: string;
  };
  readonly bagOpen: boolean;
  readonly bagItems: readonly RpgBagItem[];
  readonly hits: readonly DamageHit[];
}

export function rpgHud(world: World) {
  return og.ui.scope(world, "rpg").writable<RpgHudState>("hud", {
    vitals: { name: "Wayfarer", portrait: 0, level: 1, health: 6, healthMax: 6, mana: 0, manaMax: 0, plate: "large", down: false },
    skills: { slots: [] },
    questNameKey: "kit.rpg.quest.title",
    questSteps: [{ id: "talk", textKey: "kit.rpg.quest.talk", done: false, tag: "" }],
    conversation: { open: false, speakerKey: "kit.rpg.healer.name", line: "" },
    prompt: { visible: false, entity: 0, verbKey: "kit.rpg.prompt.talk", nameKey: "kit.rpg.healer.name" },
    bagOpen: false,
    bagItems: [],
    hits: [],
  });
}
