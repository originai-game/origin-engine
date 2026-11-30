import type { Texture } from "@origingame/engine";
import { formatNumber, t } from "@origingame/engine/ui";
import { VitalsPanel } from "../hud/vitals-panel";
import "./rpg.en.strings.ts";

export interface RpgVitalsProps {
  name: string;
  portrait: Texture | 0;
  /** Zero hides the level badge. */
  level: number;
  health: number;
  healthMax: number;
  mana: number;
  /** Zero hides the mana bar. */
  manaMax: number;
  /** large includes figures and name; compact is a party row. A compact HUD slot also requests a party row. */
  plate: string;
  down: boolean;
  class?: string | undefined;
}

/** Character vitals, rendered by the shared VitalsPanel and HudBar. */
export function RpgVitals(props: RpgVitalsProps) {
  return (
    <VitalsPanel
      appearance="rpg" label={props.name} name={props.name} portrait={props.portrait}
      levelText={props.level !== 0 ? formatNumber(props.level) : ""}
      compact={props.plate !== "large"} down={props.down}
      health={props.health} healthMax={props.healthMax} healthLabel={t("rpg.party.health")}
      healthText={t("rpg.party.figure", { now: props.health, max: props.healthMax })}
      mana={props.mana} manaMax={props.manaMax} manaLabel={t("rpg.party.mana")}
      manaText={t("rpg.party.figure", { now: props.mana, max: props.manaMax })}
      class={props.class}
    />
  );
}

export const fixtures: Record<string, Partial<RpgVitalsProps>> = {
  default: {"name":"Brenna","portrait":0,"level":12,"health":842,"healthMax":842,"mana":237,"manaMax":237,"plate":"large","down":false},
  compact: {"name":"Idris","portrait":0,"level":11,"health":40,"healthMax":82,"mana":30,"manaMax":54,"plate":"compact","down":false},
};
