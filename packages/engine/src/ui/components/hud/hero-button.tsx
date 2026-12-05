import { Show, Text, View, createSignal, packClass, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { InputGlyph } from "../../controls/input-glyph";

export interface HeroButtonProps {
  /** Extra classes on the button, after its own. */
  class?: string;
  /** Its words (End turn). */
  label: string;
  /** A short line under the words (2 actions left), also its description for a screen reader; empty is none. */
  detail?: string;
  /** primary (empty, the gold plate), premium, secondary or danger. */
  tone?: string;
  /** Shown but inert (Waiting): no press, never ready. Default false. */
  disabled?: boolean;
  /** A keycap before the words (E); empty is none. */
  key?: string;
  /** An og-input action whose bound glyph is the keycap; wins over key. */
  action?: string;
  /** A charge filling along its foot, a 0..1 fraction (a super, a focus); 1 or more lights it like ready. Negative is none. Default -1. */
  charge?: number;
  /** The game says it is the moment to press it (your turn, a super ready): it glows, breathes and a sheen sweeps it. Default false. */
  ready?: boolean;
  /** Fires when it is pressed (never while disabled); each press also kicks it. */
  onPress?: (e: UiEvent) => void;
}

/**
 * The screen's one big action the player takes next (End turn, Fight,
 * Ultimate), with its key, a line under it, a charge and when it is ready;
 * reports a press. A hero action's button: a big cut plate (primary's gold, premium's
 * richer gold, secondary's steel, danger's crimson) with a keycap and its
 * words in large condensed capitals, an optional line under them, and a
 * charge filling along its foot. Ready (the game says so, or its charge is
 * full) it glows, breathes and a sheen sweeps across it; a press kicks it.
 * Its face, words and charge are the Hero component's pack slots.
 *
 * Also known as: call to action, cta button, end turn button, main action button, big button, primary button.
 */
export function HeroButton(props: HeroButtonProps) {
  const tone = () => props.tone ?? "";
  const charge = () => props.charge ?? -1;
  const ready = () => !props.disabled && (props.ready === true || charge() >= 1);
  const presses = createSignal(0);
  const key = () => (props.key ?? "").trim();
  const action = () => (props.action ?? "").trim();
  return (
    <Button
      class={`group/hero relative flex-row items-center justify-center ${packClass("Hero", "frame")} ${tone() && tone() !== "primary" ? packClass("Hero", "frame", tone()) : ""} ${ready() ? packClass("Hero", "frame", "ready") : ""} ${props.class ?? ""}`}
      label={props.label}
      description={props.detail}
      disabled={props.disabled}
      cue="recoil"
      cueKey={presses()}
      onPress={(e) => {
        presses.set(presses() + 1);
        props.onPress?.(e);
      }}
      data-ready={ready()}
    >
      <Show when={ready()}>
        <View class={`absolute inset-y-0 start-0 ${packClass("HeroButton", "sheen")}`} />
      </Show>
      <Show when={action() !== "" || key() !== ""}>
        <InputGlyph class={packClass("HeroButton", "key")} action={action() || undefined} keyLabel={key() || undefined} size="lg" disabled={props.disabled} />
      </Show>
      <View class="flex-col items-center gap-y-1 min-w-0">
        <Text class={`whitespace-nowrap truncate max-w-full ${packClass("Hero", "label")} ${packClass("HeroButton", "label")}`}>{props.label}</Text>
        <Show when={props.detail}>
          <Text class={`whitespace-nowrap truncate max-w-full ${packClass("HeroButton", "detail")}`}>{props.detail}</Text>
        </Show>
      </View>
      <Show when={charge() >= 0}>
        <View class={packClass("Hero", "charge")} role="meter" valueMin={0} valueMax={100} valueNow={Math.min(charge(), 1) * 100}>
          <View class={`${packClass("HeroButton", "charge-fill")} ${packClass("Hero", "charge", "fill")}`} style={{ width: `${Math.min(Math.max(charge(), 0), 1) * 100}%` }} />
        </View>
      </Show>
    </Button>
  );
}

export const fixtures: Record<string, Partial<HeroButtonProps>> = {
  default: { label: "End turn", detail: "2 actions left", key: "E", ready: true },
  idle: { label: "End turn", detail: "3 actions left", key: "E" },
  premium: { label: "Ultimate", tone: "premium", key: "R", charge: 1 },
  charging: { label: "Super", detail: "Charging", key: "Q", charge: 0.6 },
  secondary: { label: "Inspect", tone: "secondary", key: "I" },
  danger: { label: "Retreat", tone: "danger", detail: "Abandon the raid", key: "X" },
  disabled: { label: "Waiting", detail: "Opponent's turn", key: "E", disabled: true },
};
