import { View, formatDuration, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import "./ability-slot.en.strings.ts";
import { Pressable } from "../../controls/pressable";
import { SlotFaceContent } from "./slot-base";

export interface CooldownProps {
  /** Extra classes on the button, after its own. */
  class?: string;
  /** Seconds left, over the icon (one decimal under 10 s, a duration from 10 s); 0 or less is ready. */
  remaining: number;
  /** The whole cooldown in seconds; the sweep shows remaining over it; 0 or less draws a full sweep while cooling. Default 1. */
  total?: number;
  /** An icon of the atlas under the sweep. */
  icon: string;
  /** Its accessible name (Dash). */
  label: string;
  /** Fires when it is pressed while ready; a cooling cell cannot be pressed. */
  onUse?: (e: UiEvent) => void;
}

/**
 * One ability or item on cooldown, with the seconds until the player can
 * use it again, from `remaining` and `total`; reports a press once ready.
 * A scene cell a game lays in a strip: its icon, the share still to run
 * swept dark over it and the seconds over that, nudging when it comes
 * ready. Shares SlotFaceContent so icon dimming and the centered cooldown
 * badge stay consistent across every slot component.
 *
 * Also known as: cooldown timer, cooldown icon, recharge timer, skill cooldown, ability timer, cooldown sweep.
 */
export function Cooldown(props: CooldownProps) {
  const cooling = () => props.remaining > 0;
  return (
    <Pressable
      class={`relative min-h-0 p-0 flex-row items-center justify-center ${packClass("Ability", "box")} ${packClass("Ability", "frame")} ${packClass("Cooldown", "button")} ${props.class ?? ""}`}
      onPress={(e) => props.onUse?.(e)}
      label={props.label}
      valueText={cooling() ? formatNumber(props.remaining, { decimals: 1 }) : t("component.ability-slot.ready")}
      disabled={cooling()}
      data-ready={!cooling()}
    >
      <View class={`absolute items-center justify-center overflow-hidden ${packClass("Ability", "face")}`}>
        <SlotFaceContent
          glyph={props.icon}
          iconClass={packClass("Ability", "icon")}
          cooling={cooling()}
          cooldownFraction={(props.total ?? 1) > 0 ? props.remaining / (props.total ?? 1) : 1}
          cooldownText={cooling() ? (props.remaining < 10 ? formatNumber(props.remaining, { decimals: 1 }) : formatDuration(props.remaining)) : undefined}
          sweepClass={packClass("Ability", "sweep")}
          cooldownTextClass={packClass("Ability", "count")}
          showCost={false}
        />
      </View>
    </Pressable>
  );
}

export const fixtures: Record<string, Partial<CooldownProps>> = {
  default: {"remaining":3.2,"total":8,"icon":"bolt","label":"Dash"},
  ready: {"remaining":0,"total":8,"icon":"bolt","label":"Dash"},
};
