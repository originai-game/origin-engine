import { Icon, Show, Text, View, createSignal, packClass, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";

export interface HoldButtonProps {
  /** Extra classes on the root (the button and its hint), after its own. */
  class?: string;
  /** Its words and accessible name (Delete save). */
  label: string;
  /** What it says while it is held (Keep holding…); empty keeps its label. */
  holding?: string;
  /** A line under it, what to do (Hold to delete), also its description for a screen reader; empty for none. */
  hint?: string;
  /** An icon of the atlas, large in the disc the hold fills round; empty for none. */
  icon?: string;
  /** An og-input action whose glyph is shown in the disc when there is no icon; empty for none (with no icon either, there is no disc). */
  action?: string;
  /** Hold duration in seconds; at least 0.1. Default 1.2. */
  duration?: number;
  /** Its role: danger (the default, a destructive confirm), primary or secondary; any other value looks like secondary. Default danger. */
  variant?: string;
  /** Shown but inert: it cannot be held. Default false. */
  disabled?: boolean;
  /** Fires once it has been held for duration seconds (letting go early fires nothing). */
  onConfirm?: (e: UiEvent) => void;
}

/** HoldButton's roles in Button's variants; secondary is Button's default look. */
const VARIANT: Record<string, "danger" | "primary" | undefined> = {
  danger: "danger",
  primary: "primary",
  secondary: undefined,
};

/**
 * Asks the player to hold to confirm an action that cannot be undone or
 * takes effort (Delete save, Revive, Plant beacon); reports when the hold
 * completes. A confirm that must be held: a tall plate with a big icon
 * in a disc, its words in capitals and a track along its foot. Holding it
 * fills the whole face from the start, the ring round the icon clockwise,
 * the disc from the bottom and the track; the words swap while held.
 * Holding it for `duration` seconds confirms: a ring of light bursts from
 * the disc and the plate stamps. A line under it says what to do.
 *
 * Also known as: hold to confirm, press and hold, long press button, hold-to-delete, charge button, hold interaction.
 */
export function HoldButton(props: HoldButtonProps) {
  const variant = () => props.variant ?? "danger";
  const duration = () => Math.max(props.duration ?? 1.2, 0.1);
  const progress = createSignal(0);
  const confirms = createSignal(0);
  const held = () => progress() > 0;
  const action = () => (props.action ?? "").trim();
  const icon = () => (props.icon ?? "").trim();
  return (
    <View class={`flex-col items-center gap-y-3 w-fit max-w-full ${props.class ?? ""}`}>
      <Button
        variant={VARIANT[variant()] ?? undefined}
        hold={duration()}
        onHold={(e) => progress.set(e.value === "0" ? 0 : Math.min(Number(e.value), 1))}
        onPress={(e) => {
          progress.set(0);
          confirms.set(confirms() + 1);
          props.onConfirm?.(e);
        }}
        label={props.label}
        description={props.hint}
        disabled={props.disabled}
        cue="stamp"
        cueKey={confirms()}
        class={`relative flex-col items-center overflow-hidden max-w-full ${packClass("Hold", "button")}`}
        data-held={held()}
      >
        <Show when={icon() !== "" || action() !== ""}>
          <View class={`relative overflow-hidden ${packClass("HoldButton", "face")}`}>
            <View class={packClass("HoldButton", "wash")} style={{ height: `${progress() * 100}%` }} />
            <View class={`absolute inset-0 ${packClass("HoldButton", "ring")}`} />
            <View class={`absolute inset-0 ${packClass("HoldButton", "ring-fill")}`} wipe={progress()} />
            <Show when={icon() !== ""} fallback={<Text glyph={action()} class={packClass("HoldButton", "glyph")} />}>
              <Icon class={packClass("HoldButton", "icon")} name={icon()} />
            </Show>
          </View>
        </Show>
        <Show when={confirms() > 0}>
          <View class={`absolute inset-0 ${packClass("HoldButton", "flash")}`} cue="flash" cueKey={confirms()} />
        </Show>
        <Text class={`text-center max-w-full truncate ${packClass("HoldButton", "label")}`}>{held() && (props.holding ?? "") !== "" ? props.holding : props.label}</Text>
        <View class={packClass("Hold", "track")}>
          <View class={packClass("Hold", "fill")} style={{ width: `${progress() * 100}%` }} />
        </View>
      </Button>
      <Show when={props.hint}>
        <Text class={`text-center whitespace-nowrap ${packClass("HoldButton", "hint")}`}>{props.hint}</Text>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<HoldButtonProps>> = {
  default: { label: "Delete save", holding: "Keep holding…", hint: "Hold to delete Slot 2", icon: "close", variant: "danger" },
  primary: { label: "Secure relay", holding: "Securing…", hint: "Hold to plant the beacon", icon: "flag", variant: "primary", duration: 2 },
  glyph: { label: "Revive Mira", holding: "Reviving…", hint: "Hold near your ally", action: "interact", variant: "secondary" },
  "label-only": { label: "Abandon quest", holding: "", hint: "Hold to abandon", variant: "secondary" },
  disabled: { label: "Delete save", holding: "Keep holding…", hint: "Unavailable during combat", icon: "close", variant: "danger", disabled: true },
  overflow: { label: "Abandon the current expedition", holding: "Keep holding to confirm", hint: "Unbanked loot is lost", icon: "close", variant: "danger" },
};
