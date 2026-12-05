import { Show, Text, View, createSignal, packClass, type UiEvent, t } from "@origingame/engine/ui";
import "./qte-prompt.en.strings.ts";
import { Progress } from "../../controls/progress";

export interface QtePromptProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The action to attempt (Evade the falling gate), also the accessible name; empty uses Respond. */
  label?: string;
  /** The displayed input hint on the keycap (Space, E), not an input binding; empty shows the action's glyph, or Press with no action. */
  keyLabel?: string;
  /** An og-input action bound by the game; empty is none. Pointer, focused keyboard/pad and this action activate the same control; in hold mode only the pointer and focused keyboard/pad do. */
  action?: string;
  /** press (the default), hold or mash. Hold emits once after holdMs; mash emits one respond per activation. The game counts responses and judges success. */
  mode?: string;
  /** The minimum hold duration in milliseconds, at least 1. Default 600. Releasing early cancels without an intent. */
  holdMs?: number;
  /** Time left as a fraction, 0 to 1 (default 0): the countdown ring. The game advances it; no clock runs here and zero does not choose a result. */
  remaining?: number;
  /** Emphasise an active countdown. The game chooses when its time budget becomes urgent. */
  urgent?: boolean;
  /** Game-supplied completion fraction, 0 to 1 (default 0); displayed for mash prompts. */
  progress?: number;
  /** active (the default), waiting, success, failure or expired. Only active accepts input; the others show their verdict. The game owns resolution and expiry. */
  state?: string;
  /** Temporarily unavailable even while active: no input, shown as Unavailable. */
  disabled?: boolean;
  /** Fires with the input event each time the player responds while active and not disabled: a press or the bound action (once per activation in press and mash), or a completed hold. The game owns resolution. */
  onRespond?: (e: UiEvent) => void;
}

/**
 * A quick-time event: the input to hit (press, hold or mash) and the time
 * left to do it, with the game's verdict once resolved; it reports each
 * response. A frameless collapsing radial-ring timing prompt centred on the action
 * keycap: an outer contracting countdown ring around an interactive keycap
 * (press, hold with live fill ring, or mash with completion bar) plus crisp
 * outlined action label over a subtle dark vignette. No web button chrome or
 * percentage prose.
 *
 * Also known as: quick time event, button prompt, timing prompt, button mash, reaction prompt, press prompt.
 */
export function QtePrompt(props: QtePromptProps) {
  const state = () => props.state ?? "active";
  const mode = () => props.mode ?? "press";
  const hold = () => mode() === "hold";
  const mash = () => mode() === "mash";
  const active = () => state() === "active" && !props.disabled;
  const remaining = () => Math.min(Math.max(props.remaining ?? 0, 0), 1);
  const stateInk = () => state() === "success" ? packClass("QtePrompt", "state", "success") : state() === "failure" || state() === "expired" ? packClass("QtePrompt", "state", "failed") : packClass("QtePrompt", "state", "waiting");
  const keyVariant = () => state() === "success" ? "success" : state() === "failure" ? "failure" : state() === "expired" ? "expired" : state() === "waiting" ? "waiting" : props.disabled ? "disabled" : props.urgent ? "urgent" : undefined;
  const ringBorder = () =>
    state() === "success"
      ? "border-success shadow-glow"
      : state() === "failure" || state() === "expired"
        ? "border-danger"
        : props.urgent
          ? "border-foe shadow-glow-sm"
          : "border-hud-accent shadow-glow-sm";
  const holdFill = createSignal(0);
  const action = () => (props.action ?? "").trim();
  const promptLabel = () => (props.label ?? "") !== "" ? props.label! : t("hud.qte-prompt.respond");
  return (
    <View
      class={`flex-col items-center justify-center max-w-prompt gap-y-2 py-2 px-4 ${packClass("QtePrompt", "root")} ${props.class ?? ""}`}
      label={promptLabel()}
      busy={state() === "waiting"}
      data-state-success={state() === "success"}
      data-state-failed={state() === "failure" || state() === "expired"}
    >
      <Text class={`px-3 py-0.5 rounded-capsule bg-surface/95 border-hairline border-border shadow-plate text-center font-bold tracking-md max-w-full ${packClass("QtePrompt", "label")}`}>
        {promptLabel()}
      </Text>
      {/* Collapsing radial timing ring centered directly on the interactive keycap */}
      <View class="relative flex items-center justify-center size-ultimate">
        {/* Contracting timing halo & analytic radial-wipe border ring (siblings of button so progressbar stays exposed in semantic tree) */}
        <Show when={active()}>
          <View
            class="absolute inset-0 rounded-full pointer-events-none border-thick border-fx-gold/75"
            role="progressbar"
            label={t("hud.qte-prompt.time")}
            valueMin={0}
            valueMax={100}
            valueNow={remaining() * 100}
            valueText={t("hud.qte-prompt.remaining", { value: remaining() })}
            style={{ transform: `scale(${1 + remaining() * 0.42})`, opacity: 0.35 + (1 - remaining()) * 0.65 }}
          />
        </Show>
        <View
          class={`relative flex items-center justify-center size-full rounded-full bg-surface/95 border-regular ${ringBorder()} ${active() ? "cursor-pointer" : "opacity-muted"} focus-visible:@Focus.ring`}
          role="button"
          tabIndex={active() ? 0 : undefined}
          label={promptLabel()}
          valueText={active() ? t("hud.qte-prompt.active") : undefined}
          disabled={!active()}
          hold={hold() ? Math.max(props.holdMs ?? 600, 1) / 1000 : undefined}
          onHold={hold() ? (e: UiEvent) => holdFill.set(e.value === "0" ? 0 : Math.min(Number(e.value), 1)) : undefined}
          onPress={(e) => {
            if (!active()) return;
            holdFill.set(0);
            props.onRespond?.(e);
          }}
          onAction={action() !== "" && !hold() ? { [action()]: (e) => { if (active()) props.onRespond?.(e); } } : undefined}
        >
          {/* Hold fill arc */}
          <Show when={hold() && holdFill() > 0}>
            <View
              class="absolute inset-xs rounded-full pointer-events-none bg-accent/45"
              wipe={holdFill()}
            />
          </Show>
          {/* Tactile center keycap */}
          <View class={`relative flex items-center justify-center min-w-lg h-lg px-2.5 rounded-card shadow-key ${packClass("Qte", "key")} ${packClass("Qte", "key", keyVariant())}`}>
            <Show
              when={(props.keyLabel ?? "") !== ""}
              fallback={
                <Show when={action() !== ""} fallback={<Text class={`text-center font-bold whitespace-nowrap ${packClass("QtePrompt", "key")}`}>{t("hud.qte-prompt.press")}</Text>}>
                  <Text class={`${packClass("QtePrompt", "key-glyph")} whitespace-nowrap`} glyph={action()} />
                </Show>
              }
            >
              <Text class={`text-center font-bold whitespace-nowrap ${packClass("QtePrompt", "key")}`}>{props.keyLabel}</Text>
            </Show>
          </View>
        </View>
        <Show when={active()}>
          <View class={`absolute inset-0 pointer-events-none ${packClass("Qte", "key-track")} nine-none bg-transparent rounded-full border-thick border-border/35`} />
          <View
            class={`absolute inset-0 pointer-events-none ${packClass("Qte", "key-fill")} nine-none bg-transparent rounded-full border-thick ${props.urgent ? "border-foe" : "border-hud-accent"}`}
            wipe={remaining()}
          />
        </Show>
      </View>
      {/* Mode cue pill (HOLD / MASH) or resolved verdict */}
      <Show when={active() && (hold() || mash())}>
        <Text class={`px-2.5 py-0.5 rounded-capsule bg-surface/95 border-hairline border-border shadow-plate text-xs font-bold uppercase tracking-label text-accent-ink ${packClass("QtePrompt", "mode")}`}>
          {hold() ? t("hud.qte-prompt.hold") : t("hud.qte-prompt.mash")}
        </Text>
      </Show>
      <Show when={mash() && active()}>
        <Progress size="sm" class="w-4xl max-w-full" value={Math.min(Math.max(props.progress ?? 0, 0), 1) * 100} label={t("hud.qte-prompt.progress")} />
      </Show>
      <Show when={state() !== "active" || props.disabled}>
        <Text class={`px-2.5 py-0.5 rounded-capsule bg-surface/95 border-hairline border-border shadow-plate text-center font-bold uppercase tracking-label text-fg ${packClass("QtePrompt", "result")} ${stateInk()}`} role="status">
          {state() === "success" ? t("hud.qte-prompt.success") : state() === "failure" ? t("hud.qte-prompt.failure") : state() === "expired" ? t("hud.qte-prompt.expired") : state() === "waiting" ? t("hud.qte-prompt.waiting") : t("hud.qte-prompt.disabled")}
        </Text>
      </Show>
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
