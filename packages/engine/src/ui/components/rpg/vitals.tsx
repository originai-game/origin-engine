import type { Texture } from "@origingame/engine";
import { formatNumber, t } from "@origingame/engine/ui";
import { VitalsPanel } from "../hud/vitals-panel";
import "./rpg.en.strings.ts";

export interface RpgVitalsProps {
  /** The character's name, over the bars on a large plate; also the panel's label. */
  name: string;
  /** A portrait texture (og.load.texture); 0 draws the person glyph. */
  portrait: Texture | 0;
  /** The level, on a badge under the portrait. Zero hides the level badge. */
  level: number;
  /** Health now: the health bar and, on a large plate, its figure (now / most) inside it. */
  health: number;
  /** Most health, the bar's scale; 0 draws an empty bar. */
  healthMax: number;
  /** Mana now: the mana bar and, on a large plate, its figure beside it. */
  mana: number;
  /** Most mana. Zero hides the mana bar. */
  manaMax: number;
  /** large includes figures and name; compact (any other value) is a party row. A compact HUD slot also requests a party row. */
  plate: string;
  /** Out of the fight: the whole panel dims. */
  down: boolean;
  /** Classes after its own on the panel's root (a placement, a width). */
  class?: string | undefined;
}

/**
 * A character's health and mana with portrait, name and level, as a full
 * plate or a compact party row. Character vitals, rendered by the shared
 * VitalsPanel and HudBar.
 *
 * Also known as: health bar, unit frame, hp mp bars, player frame, character status, party member frame.
 */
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
