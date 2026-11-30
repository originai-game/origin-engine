import { Icon, Show, Text, View, createSignal, packClass, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";

export interface HoldButtonProps {
  class?: string;
  /** Its words and accessible name (Delete save). */
  label: string;
  /** What it says while it is held (Keep holding…); empty keeps its label. */
  holding?: string;
  /** A line under it, what to do (Hold to delete); empty for none. */
  hint?: string;
  /** An icon of the atlas before the label; empty for none. */
  icon?: string;
  /** An og-input action whose glyph is shown as a hint; empty for none. */
  action?: string;
  /** Hold duration in seconds. Default 1.2. */
  duration?: number;
  /** Its role: danger (the default, a destructive confirm), primary or secondary. Default danger. */
  variant?: string;
  /** Shown but inert. */
  disabled?: boolean;
  /** Confirmed, by holding it for duration seconds. */
  onConfirm?: (e: UiEvent) => void;
}

/** HoldButton's roles in Button's variants; secondary is Button's default look. */
const VARIANT: Record<string, "danger" | "primary" | undefined> = {
  danger: "danger",
  primary: "primary",
  secondary: undefined,
};

/**
 * A confirm that must be held (Delete save): its icon and words, what it
 * says while it is held, and a line under it saying what to do. Holding
 * it for `duration` seconds confirms; an accent bar fills inside the
 * button's face below the words, which swap while held.
 */
export function HoldButton(props: HoldButtonProps) {
  const variant = () => props.variant ?? "danger";
  const duration = () => Math.max(props.duration ?? 1.2, 0.1);
  const progress = createSignal(0);
  const held = () => progress() > 0;
  const action = () => (props.action ?? "").trim();
  return (
    <View class={`flex-col items-center max-w-full ${props.class ?? ""}`}>
      <Button
        variant={VARIANT[variant()] ?? undefined}
        hold={duration()}
        onHold={(e) => progress.set(e.value === "0" ? 0 : Math.min(Number(e.value), 1))}
        onPress={(e) => {
          progress.set(0);
          props.onConfirm?.(e);
        }}
        label={props.label}
        disabled={props.disabled}
        class={`relative flex-col gap-2 overflow-hidden max-w-full ${packClass("Hold", "button")}`}
      >
        <View class="flex-row items-center justify-center gap-2 max-w-full">
          <Show when={action() !== ""}>
            <Text glyph={action()} class="@Layout.content pointer-coarse:hidden text-lg leading-none" />
          </Show>
          <Show when={props.icon}>
            <Icon class="size-icon-sm @Layout.content" name={props.icon} />
          </Show>
          <Text class="text-center">{held() && (props.holding ?? "") !== "" ? props.holding : props.label}</Text>
        </View>
        <View class={packClass("Hold", "track")}>
          <View class={packClass("Hold", "fill")} style={{ width: `${progress() * 100}%` }} />
        </View>
      </Button>
      <Show when={props.hint}>
        <Text class={`text-center text-caption mt-1 ${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tag")} text-fg-muted`}>{props.hint}</Text>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<HoldButtonProps>> = {
  default: {"label":"Delete save","holding":"Keep holding…","hint":"Hold to delete","icon":"close","action":"","variant":"danger","disabled":false},
  "label-only": {"label":"Secure checkpoint","holding":"","hint":"Hold to secure","icon":"","action":"","variant":"primary","disabled":false},
  disabled: {"label":"Delete save","holding":"Keep holding…","hint":"Unavailable during combat","icon":"close","action":"","variant":"danger","disabled":true},
  overflow: {"label":"Abandon the current expedition","holding":"Keep holding to confirm","hint":"Hold to abandon the expedition","icon":"close","action":"","variant":"danger","disabled":false},
};
