import { View, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";

export interface PressableProps extends HostProps {
  disabled?: boolean | undefined;
  pressed?: boolean | undefined;
  selected?: boolean | undefined;
  label?: string | undefined;
  description?: string | undefined;
  valueText?: string | undefined;
  role?: HostProps["role"];
  name?: string | undefined;
  id?: string | undefined;
  tabIndex?: number | undefined;
  autofocus?: boolean | undefined;
  class?: string | undefined;
  onPress?: ((e: UiEvent) => void) | undefined;
  onLongPress?: ((e: UiEvent) => void) | undefined;
  onPointerDown?: ((e: UiEvent) => void) | undefined;
  onPointerMove?: ((e: UiEvent) => void) | undefined;
  onFocus?: ((e: UiEvent) => void) | undefined;
  onBlur?: ((e: UiEvent) => void) | undefined;
  onAction?: HostProps["onAction"];
  sound?: HostProps["sound"];
  children?: any;
}

/**
 * Bare interactive press target with zero visual chrome (no button plate, frame, padding, or min-height).
 * Use for slots, tiles, cards, world labels, and custom hit targets that supply their own visual surface.
 */
export function Pressable(props: PressableProps): UiChild {
  return (
    <View
      {...props}
      agentId={props.id}
      role={props.role ?? "button"}
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      disabled={props.disabled}
      pressed={props.pressed}
      data-pressed={props.pressed}
      onPress={props.disabled ? undefined : props.onPress}
      class={`flex-none focus-visible:outline-2 focus-visible:outline-amber-400/80 ${props.class ?? ""}`}
    />
  );
}
