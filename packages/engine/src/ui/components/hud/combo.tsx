import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { Progress } from "../../controls/progress";
import { HudLabel } from "./hud-plate";
import "./combo.en.strings.ts";

export interface ComboProps {
  /** Extra classes on the readout, after its own. */
  class?: string;
  /** The game's combo count, shown at zero too. Default 0. */
  count?: number;
  /** The game's multiplier, shown as ×2.5 beside the count; it is not derived from count. Default 1. */
  multiplier?: number;
  /** Remaining window, a 0..1 fraction on a small bar; negative hides the timer. The game advances it. Default -1. */
  remaining?: number;
  /** idle, active (the count beats on each change) or broken (Chain broken, shaking); zero remaining does not determine gameplay results. Default idle. */
  state?: string;
  /** A custom heading; empty uses Combo. Default "". */
  label?: string;
  /** Hide the plate completely while idle with zero combo. Default false. */
  hideWhenIdle?: boolean;
}

/**
 * Shows the player's running combo: the hit count, the score multiplier,
 * the time left to extend the chain and when it breaks. The combo readout,
 * frameless over a soft shade (HudPlate minimal): the
 * heading as a caption, the count as a huge slanted figure lit with a
 * gradient while the chain runs, its multiplier beside it, a broken-chain
 * cue in danger when broken, and the window's progress while it runs. A
 * status: its changes announce. Read only; the game owns the count and the
 * window.
 *
 * Also known as: combo counter, hit counter, chain counter, streak, multiplier, combo meter.
 */
export function Combo(props: ComboProps) {
  const state = () => props.state ?? "idle";
  const hidden = () => (props.hideWhenIdle ?? false) && state() === "idle" && (props.count ?? 0) <= 0;
  return (
    <Show when={!hidden()}>
      <View
        class={`group/combo relative flex-col max-w-full px-3 py-1.5 gap-y-0.5 ${packClass("Combo", "plate")} ${props.class ?? ""}`}
        role="status"
        data-active={state() === "active"}
        data-broken={state() === "broken"}
        data-idle={state() === "idle"}
      >
        <View class="absolute inset-0 pointer-events-none bg-gradient-to-r from-stage/85 via-stage/70 to-transparent rounded-panel" />
        <Show when={state() === "broken"}>
          <View class="absolute inset-x-0 top-0 h-indicator bg-danger pointer-events-none rounded-capsule" />
        </Show>
        <HudLabel class={`relative text-shadow-lift ${packClass("Combo", "label")} text-stage-muted`}>{props.label || t("hud.combo.name")}</HudLabel>
        <View class="relative flex-row flex-wrap items-baseline gap-x-2 max-w-full">
          <Text cue="beat" cueKey={state() === "active" ? props.count ?? 0 : 0} class={`text-shadow-soft ${packClass("Count", "roll")} ${packClass("Combo", "count")} pe-1 ${packClass("Combo", "count-type")} text-stage-fg whitespace-nowrap`}>
            {formatNumber(Math.max(props.count ?? 0, 0))}
          </Text>
          <Text class={`text-shadow-lift ${packClass("Combo", "multiplier")} ${packClass("Combo", "multiplier-type")} text-fx-gold whitespace-nowrap`}>{t("hud.combo.multiplier", { value: props.multiplier ?? 1 })}</Text>
        </View>
        <Show when={state() === "broken"}>
          <HudLabel class={`relative text-shadow-lift ${packClass("Combo", "broken")} text-stage-danger animate-shake`}>{t("hud.combo.broken")}</HudLabel>
        </Show>
        <Show when={(props.remaining ?? -1) >= 0}>
          <Progress size="sm" value={Math.min(Math.max(props.remaining ?? 0, 0), 1) * 100} label={t("hud.combo.window")} class="relative w-full mt-0.5" />
        </Show>
      </View>
    </Show>
  );
}

export const fixtures: Record<string, Partial<ComboProps>> = {
  default: {"count":17,"multiplier":2.5,"remaining":0.65,"state":"active","label":""},
  idle: {"count":0,"multiplier":1,"remaining":-1,"state":"idle"},
  broken: {"count":17,"multiplier":1,"remaining":0,"state":"broken"},
  overflow: {"count":1234567,"multiplier":12.5,"remaining":0.05,"state":"active","label":"Uninterrupted expedition chain"},
};
