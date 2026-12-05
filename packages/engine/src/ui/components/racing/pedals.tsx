import { View, packClass, t } from "@origingame/engine/ui";
import "./racing.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudLabel, HudPlate } from "../hud/hud-plate";

export interface RacingPedalsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The throttle's travel now as a 0..1 fraction; values outside are clamped. */
  throttle: number;
  /** The brake's travel now as a 0..1 fraction; values outside are clamped. */
  brake: number;
}

/**
 * How far the player is pressing the throttle and the brake, from
 * `throttle` and `brake`. At the bottom left: two leaning upright wells
 * filled from the foot, green and red, each named under it. Read only.
 *
 * Also known as: input display, pedal input, throttle gauge, brake gauge, input telemetry, accelerator meter.
 */
export function RacingPedals(props: RacingPedalsProps) {
  const slot = useDockedHudSlot();
  return (
    <View class={`@container/pedals-body @Layout.content group/pedals w-full max-w-pane-xs flex-row ${packClass("RacingPedals", "root")} ${props.class ?? ""}`} role="group" label={t("racing.pedals.name")} data-compact={slot?.().compact}>
      <HudPlate variant="tactical" compact row class="flex-wrap items-end gap-x-3">
      <View class="flex-col items-center gap-y-1.25">
        <View
          class={`relative w-meter-thick h-3xl overflow-hidden ${packClass("RacingPedals", "track")} group-data-compact/pedals:w-meter-lg group-data-compact/pedals:h-xxl`}
          role="meter"
          label={t("racing.pedals.throttleName")}
          valueMin={0}
          valueMax={100}
          valueNow={props.throttle <= 0 ? 0 : props.throttle >= 1 ? 100 : props.throttle * 100}
        >
          <View class={`absolute bottom-0 left-0 w-full ${packClass("RacingPedals", "throttle")}`} style={{ height: `${(props.throttle <= 0 ? 0 : props.throttle >= 1 ? 1 : props.throttle) * 100}%` }} />
        </View>
        <HudLabel class={packClass("RacingPedals", "label")}>{t("racing.pedals.throttle")}</HudLabel>
      </View>
      <View class="flex-col items-center gap-y-1.25">
        <View
          class={`relative w-meter-thick h-3xl overflow-hidden ${packClass("RacingPedals", "track")} group-data-compact/pedals:w-meter-lg group-data-compact/pedals:h-xxl`}
          role="meter"
          label={t("racing.pedals.brakeName")}
          valueMin={0}
          valueMax={100}
          valueNow={props.brake <= 0 ? 0 : props.brake >= 1 ? 100 : props.brake * 100}
        >
          <View class={`absolute bottom-0 left-0 w-full ${packClass("RacingPedals", "brake")}`} style={{ height: `${(props.brake <= 0 ? 0 : props.brake >= 1 ? 1 : props.brake) * 100}%` }} />
        </View>
        <HudLabel class={packClass("RacingPedals", "label")}>{t("racing.pedals.brake")}</HudLabel>
      </View>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<RacingPedalsProps>> = {
  default: { "throttle": 0.86, "brake": 0.12 },
  braking: { "throttle": 0, "brake": 1 },
  empty: { "throttle": 0, "brake": 0 },
  overflow: { "throttle": 4, "brake": -2 },
};
