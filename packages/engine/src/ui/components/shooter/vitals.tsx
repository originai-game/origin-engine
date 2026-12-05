import { formatNumber, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { VitalsPanel } from "../hud/vitals-panel";
import "./shooter.en.strings.ts";

export interface ShooterVitalsProps {
  /** The player's name, over the bars; empty or absent hides it. */
  name?: string;
  /** The level, as Lv n beside the name; 0 or less hides it. */
  level?: number;
  /** A portrait texture (og.load.texture); 0 or absent draws the person glyph. */
  portrait?: Texture | 0;
  /** Health now: the bar and its figure over its most, above the bar. */
  health: number;
  /** Most health, the bar's scale. Default 100. */
  healthMax?: number;
  /** Health before the latest loss, held behind the fill. */
  ghost?: number;
  /** Shield now, on its own bar under the health bar. */
  shield?: number;
  /** Most shield. Zero hides the separate shield track. */
  shieldMax?: number;
  /** Shield per cell. Default 25. */
  segment?: number;
  /** Health fraction at or below which danger is shown (the bar and the plate's edge). Default 0.3. */
  low?: number;
  /** Classes after its own on the panel's root (a placement, a width). */
  class?: string | undefined;
}

/**
 * The player's health and shield, with name, level and portrait, and the
 * health just lost to the latest hit. Shooter vitals, rendered by the
 * shared VitalsPanel and HudBar.
 *
 * Also known as: health bar, shield bar, hp bar, armour bar, player status, unit frame.
 */
export function ShooterVitals(props: ShooterVitalsProps) {
  const max = () => props.healthMax ?? 100;
  return (
    <VitalsPanel
      appearance="shooter" label={t("shooter.vitals.name")} name={props.name} portrait={props.portrait}
      levelText={(props.level ?? 0) > 0 ? t("shooter.vitals.level", { level: props.level ?? 0 }) : ""}
      health={props.health} healthMax={max()} healthLabel={t("shooter.vitals.health")}
      healthText={`${formatNumber(props.health)} ${t("shooter.vitals.max", { max: formatNumber(max()) })}`}
      healthSummary={formatNumber(props.health)} healthMaximumText={t("shooter.vitals.max", { max: formatNumber(max()) })}
      ghost={props.ghost} low={props.health <= max() * (props.low ?? 0.3)}
      shield={props.shield} shieldMax={props.shieldMax} shieldLabel={t("shooter.vitals.shield")} segment={props.segment ?? 25}
      class={props.class}
    />
  );
}

export const fixtures: Record<string, Partial<ShooterVitalsProps>> = {
  default: {"name":"Ysolde","level":24,"portrait":0,"health":64,"healthMax":100,"ghost":82,"shield":75,"shieldMax":100,"segment":25,"low":0.3},
  full: {"name":"Ysolde","level":24,"portrait":0,"health":100,"healthMax":100,"ghost":0,"shield":100,"shieldMax":100,"segment":25,"low":0.3},
  low: {"name":"Ysolde","level":24,"portrait":0,"health":18,"healthMax":100,"ghost":41,"shield":0,"shieldMax":100,"segment":25,"low":0.3},
  critical: {"name":"Ysolde","level":24,"portrait":0,"health":3,"healthMax":100,"ghost":12,"shield":0,"shieldMax":100,"segment":25,"low":0.3},
  noshield: {"name":"","level":0,"portrait":0,"health":150,"healthMax":200,"ghost":0,"shield":0,"shieldMax":0,"segment":25,"low":0.3},
  overflow: {"name":"Ysolde Varrenhallow-Okonkwo of the Ninth Relay Company","level":1234,"portrait":0,"health":12345,"healthMax":99999,"ghost":20000,"shield":250,"shieldMax":300,"segment":50,"low":0.3},
};
