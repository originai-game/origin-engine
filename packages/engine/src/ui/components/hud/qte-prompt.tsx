import { Show, Text, View, createSignal, packClass, type UiEvent, t } from "@origingame/engine/ui";
import "./qte-prompt.en.strings.ts";
import { Button } from "../../controls/button";
import { Progress } from "../../controls/progress";
import { HudPlate, type HudPlateAccent, type HudPlateTone } from "./hud-plate";

export interface QtePromptProps {
  class?: string;
  /** The action to attempt; empty uses Respond. */
  label?: string;
  /** The displayed input hint, not an input binding; empty hides it. */
  keyLabel?: string;
  /** An og-input action bound by the game. Pointer, focused keyboard/pad and this action activate the same control. */
  action?: string;
  /** press, hold or mash. Hold emits once after holdMs; mash emits one respond per activation. The game counts responses and judges success. */
  mode?: string;
  /** The minimum hold duration in milliseconds, at least 1. Releasing early cancels without an intent. */
  holdMs?: number;
  /** Time left as a fraction, 0 to 1. The game advances it; no clock runs here and zero does not choose a result. */
  remaining?: number;
  /** Emphasize an active countdown. The game chooses when its time budget becomes urgent. */
  urgent?: boolean;
  /** Game-supplied completion fraction, 0 to 1; displayed for mash prompts. */
  progress?: number;
  /** active, waiting, success, failure or expired. Only active accepts input; the game owns resolution and expiry. */
  state?: string;
  /** Temporarily unavailable even while active. */
  disabled?: boolean;
  /** Respond; the game owns resolution. */
  onRespond?: (e: UiEvent) => void;
}

/**
 * A keyed prompt over the scene: what to attempt, a big trigger (press,
 * hold or mash — the hold runs holdMs with its fill, and confirms when it
 * completes), its state in words, and the game-supplied time left around
 * its input cap and as a percentage below. A mash also shows its response
 * progress. Only the active state accepts input; the game owns resolution
 * and expiry. Read only beyond the respond.
 */
export function QtePrompt(props: QtePromptProps) {
  const state = () => props.state ?? "active";
  const hold = () => (props.mode ?? "press") === "hold";
  const active = () => state() === "active" && !props.disabled;
  const remaining = () => Math.min(Math.max(props.remaining ?? 0, 0), 1);
  const stateInk = () => state() === "success" ? "text-success" : state() === "failure" || state() === "expired" ? "text-danger" : "text-fg-muted";
  const keyVariant = () => state() === "success" ? "success" : state() === "failure" ? "failure" : state() === "expired" ? "expired" : state() === "waiting" ? "waiting" : props.disabled ? "disabled" : props.urgent ? "urgent" : undefined;
  const plateAccent = (): HudPlateAccent => (props.urgent && active()) || state() !== "active" ? "glow" : "top";
  const plateTone = (): HudPlateTone => state() === "success" ? "ally" : state() === "failure" || state() === "expired" ? "danger" : props.urgent ? "warn" : "accent";
  const holdFill = createSignal(0);
  const action = () => (props.action ?? "").trim();
  return (
    <View
      class={`flex-col max-w-full transition duration-fast ease-out starting:opacity-0 starting:scale-95 data-state-failed:animate-shake data-state-success:animate-beat ${props.class ?? ""}`}
      label={(props.label ?? "") !== "" ? props.label : t("hud.qte-prompt.respond")}
      busy={state() === "waiting"}
      data-state-success={state() === "success"}
      data-state-failed={state() === "failure" || state() === "expired"}
    >
      <HudPlate variant="tactical" accent={plateAccent()} tone={plateTone()} class="max-w-full gap-y-2">
        <Text class="text-sm font-bold text-fg">{(props.label ?? "") !== "" ? props.label : t("hud.qte-prompt.respond")}</Text>
        <View class="relative flex-row items-center justify-center gap-x-2 max-w-full">
          <View class={`size-xl px-2 ${packClass("Qte", "key")} ${packClass("Qte", "key", keyVariant())}`}>
            <Show when={active()}>
              <View class={packClass("Qte", "key-track")} />
              <View
                class={packClass("Qte", "key-fill")}
                wipe={remaining()}
              />
            </Show>
            <Show
              when={(props.keyLabel ?? "") !== ""}
              fallback={
                <Show when={action() !== ""}>
                  <Text class="text-caption font-bold whitespace-nowrap" glyph={action()} />
                </Show>
              }
            >
              <Text class="text-caption leading-none font-bold text-center whitespace-nowrap text-shadow-none">{props.keyLabel}</Text>
            </Show>
          </View>
          <Button
            variant={props.urgent ? "danger" : "primary"}
            class={`relative @Layout.fill flex-col items-center justify-center min-h-control max-w-full gap-y-2 overflow-hidden ${hold() ? packClass("Hold", "button") : ""}`}
            label={(props.label ?? "") !== "" ? props.label : t("hud.qte-prompt.respond")}
            hold={hold() ? Math.max(props.holdMs ?? 600, 1) / 1000 : undefined}
            onHold={hold() ? (e: UiEvent) => holdFill.set(e.value === "0" ? 0 : Math.min(Number(e.value), 1)) : undefined}
            onPress={(e) => {
              holdFill.set(0);
              props.onRespond?.(e);
            }}
            onAction={action() !== "" && !hold() ? { [action()]: (e) => props.onRespond?.(e) } : undefined}
            disabled={!active()}
          >
            <Text class="@Layout.text text-xs font-bold tracking-label uppercase">
              {hold() ? t("hud.qte-prompt.hold") : (props.mode ?? "press") === "mash" ? t("hud.qte-prompt.mash") : t("hud.qte-prompt.press")}
            </Text>
            <Show when={hold()}>
              <View class={packClass("Hold", "track")}>
                <View class={packClass("Hold", "fill")} style={{ width: `${holdFill() * 100}%` }} />
              </View>
            </Show>
          </Button>
        </View>
        <Show when={active()}>
          <Text class="text-caption text-center font-semibold tabular-nums text-fg-muted" role="progressbar" label={t("hud.qte-prompt.time")} valueMin={0} valueMax={100} valueNow={remaining() * 100}>
            {t("hud.qte-prompt.remaining", { value: remaining() })}
          </Text>
        </Show>
        <Show when={state() !== "active" || props.disabled}>
          <Text class={`text-caption text-center font-semibold ${stateInk()}`} role="status">
            {state() === "success" ? t("hud.qte-prompt.success") : state() === "failure" ? t("hud.qte-prompt.failure") : state() === "expired" ? t("hud.qte-prompt.expired") : state() === "waiting" ? t("hud.qte-prompt.waiting") : t("hud.qte-prompt.disabled")}
          </Text>
        </Show>
        <Show when={(props.mode ?? "press") === "mash"}>
          <Progress size="md" value={Math.min(Math.max(props.progress ?? 0, 0), 1) * 100} label={t("hud.qte-prompt.progress")} />
        </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<QtePromptProps>> = {
  default: {"label":"Evade the falling gate","keyLabel":"Space","action":"","mode":"press","holdMs":600,"remaining":0.6,"urgent":false,"progress":0,"state":"active","disabled":false},
  urgent: {"remaining":0.15,"urgent":true},
  urgentLong: {"keyLabel":"Right trigger","remaining":0.15,"urgent":true},
  hold: {"label":"Brace the gate","keyLabel":"E","mode":"hold","holdMs":600,"remaining":0.6,"progress":0,"state":"active","disabled":false},
  mash: {"label":"Break free","keyLabel":"Space","mode":"mash","progress":0.4,"remaining":0.35,"holdMs":600,"state":"active","disabled":false},
  success: {"state":"success","remaining":0.2,"mode":"press","holdMs":600,"progress":0,"disabled":false},
  failure: {"state":"failure","remaining":0.1,"mode":"press","holdMs":600,"progress":0,"disabled":false},
  expired: {"state":"expired","remaining":0,"mode":"press","holdMs":600,"progress":0,"disabled":false},
  waiting: {"state":"waiting","mode":"press","holdMs":600,"remaining":1,"progress":0,"disabled":false},
  disabled: {"disabled":true,"mode":"press","holdMs":600,"remaining":1,"progress":0,"state":"active"},
  overflow: {"label":"Brace the damaged northern observatory mechanism","keyLabel":"Right trigger","mode":"hold","holdMs":600,"remaining":0.5,"progress":0,"state":"active","disabled":false},
};
