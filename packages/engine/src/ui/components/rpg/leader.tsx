import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { packClass, Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import { HudBar } from "../hud/bar";
import { HudPortrait } from "../hud/portrait";
import "./rpg.en.strings.ts";

export interface RpgLeaderProps {
  /** Classes after its own on the root (a placement, a width). */
  class?: string;
  /** The leader's name; empty hides it. */
  name: string;
  /** The level beside the name (Lv 42); 0 or less hides it. */
  level: number;
  /** A head-and-shoulders texture (og.load.texture); 0 draws the person glyph. */
  portrait: Texture | 0;
  /** Health now, shown as a figure over its most and as the fat bar; a negative figure reads 0. */
  health: number;
  /** Most health; 0 hides the figure and leaves the bar empty. */
  healthMax: number;
  /** Health before the latest loss: a warm ghost behind the fill that drains after it (at or under health: none). */
  ghost: number;
  /** Mana now. */
  mana: number;
  /** Most mana; 0 hides the mana bar. */
  manaMax: number;
  /** Stamina (or energy) now. */
  stamina: number;
  /** Most stamina; 0 hides the stamina bar. */
  staminaMax: number;
  /** Stamina per cell of the stamina bar (one dodge's cost); 0 draws it whole. Default 0. */
  segment?: number;
  /** The share of health, 0 to 1, at or under which it is low: the fill turns to danger and the bar's rim glows (0.25). Default 0.25. */
  low?: number;
}

/**
 * The party leader's health, mana and stamina, with name, level and
 * portrait, and the health just lost to the latest hit. The leader's vitals
 * at the screen's top corner, built from the RPG HUD's blocks: a portrait
 * in a large octagon, the name and level, health as a figure over its
 * most, and three bars: a fat health bar that leaves a warm ghost when it
 * drops and turns to danger when low, a mana bar and a stamina bar cut
 * into cells. Read only.
 *
 * Also known as: player frame, unit frame, health bar, hp mp bars, stamina bar, player vitals.
 */

export function RpgLeader(props: RpgLeaderProps) {
  const dock = useDockedHudSlot();
  const low = () => props.healthMax > 0 && props.health <= props.healthMax * (props.low ?? 0.25);
  return (
    <View class={`group/dock-rpg-leader @container/leader-body @Layout.content flex-row items-center gap-x-md w-pane-sm max-w-full ${packClass("RpgLeader", "frame")} ${packClass("Hud", "text")} ${props.class ?? ""}`} role="group" label={props.name !== "" ? props.name : t("rpg.party.health")} data-compact={dock?.().compact}>
      {/* Portrait: the HUD's portrait block. */}
      <View class="@Layout.content">
        <HudPortrait portrait={props.portrait} dimmed={false} />
      </View>
      {/* Body: the name and level take the row first, the figure at its
          end; the bars, each shorter and thinner than the one above. */}
      <View class="flex-col @Layout.viewport gap-y-1.25 group-data-compact/dock-rpg-leader:gap-y-1">
        <View class="flex-row flex-wrap items-baseline gap-x-1 @Layout.text">
          <View class="flex-row items-baseline gap-x-1 @Layout.text">
            <Show when={props.name !== ""}>
              <Text class={`@Layout.text ${packClass("RpgLeader", "name")} whitespace-nowrap overflow-hidden`}>
                {props.name}
              </Text>
            </Show>
            <Show when={props.level > 0}>
              <Text class={`${packClass("RpgLeader", "level")} whitespace-nowrap`}>
                {t("rpg.leader.level", { level: props.level })}
              </Text>
            </Show>
          </View>
          <Show when={props.healthMax > 0}>
            <View class="flex-row items-baseline gap-x-1 ms-auto ">
              <Text class={`${packClass("RpgLeader", "health")} whitespace-nowrap`} data-low={low()}>
                {formatNumber(props.health < 0 ? 0 : props.health)}
              </Text>
              <Text class={`${packClass("RpgLeader", "health-max")} whitespace-nowrap`}>
                {t("rpg.leader.max", { max: formatNumber(props.healthMax) })}
              </Text>
            </View>
          </Show>
        </View>
        <HudBar value={props.health} max={props.healthMax} ghost={props.ghost} low={low()} thick />
        <Show when={props.manaMax > 0}>
          <View class="w-43/50">
            <HudBar value={props.mana} max={props.manaMax} kind="mana" />
          </View>
        </Show>
        <Show when={props.staminaMax > 0}>
          <View class="w-18/25">
            <HudBar value={props.stamina} max={props.staminaMax} kind="stamina" segment={props.segment ?? 0} />
          </View>
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgLeaderProps>> = {
  default: {"name":"Ysolde","level":42,"portrait":0,"health":2184,"healthMax":3420,"ghost":2668,"mana":72,"manaMax":100,"stamina":5,"staminaMax":8,"segment":1,"low":0.25},
  full: {"name":"Ysolde","level":42,"portrait":0,"health":3420,"healthMax":3420,"ghost":0,"mana":100,"manaMax":100,"stamina":8,"staminaMax":8,"segment":1,"low":0.25},
  low: {"name":"Ysolde","level":42,"portrait":0,"health":610,"healthMax":3420,"ghost":1500,"mana":12,"manaMax":100,"stamina":1,"staminaMax":8,"segment":1,"low":0.25},
  critical: {"name":"Ysolde","level":42,"portrait":0,"health":42,"healthMax":3420,"ghost":300,"mana":0,"manaMax":100,"stamina":0,"staminaMax":8,"segment":1,"low":0.25},
  empty: {"name":"","level":0,"portrait":0,"health":0,"healthMax":0,"ghost":0,"mana":0,"manaMax":0,"stamina":0,"staminaMax":0,"segment":0,"low":0.25},
  overflow: {"name":"Ysolde Varrenhallow of the Ninefold Gate and the Ashen Vale","level":1234,"portrait":0,"health":123456,"healthMax":999999,"ghost":200000,"mana":99999,"manaMax":99999,"stamina":37,"staminaMax":40,"segment":4,"low":0.25},
};
