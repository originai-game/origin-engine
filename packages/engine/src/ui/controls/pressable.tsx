import { View, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";

export interface PressableProps extends HostProps {
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Toggle button pressed state. */
  pressed?: boolean | undefined;
  /** Whether this control is currently selected. */
  selected?: boolean | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** Human-readable value text announced to screen readers. */
  valueText?: string | undefined;
  /** Explicit ARIA role override. */
  role?: HostProps["role"];
  /** Stable control name for focus navigation (`focusNext*`). */
  name?: string | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Keyboard focus order index (`-1` removes from Tab order). */
  tabIndex?: number | undefined;
  /** Focuses this control automatically when mounted. */
  autofocus?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Fired when activated by pointer click, Enter, Space, or confirm action. */
  onPress?: ((e: UiEvent) => void) | undefined;
  /** Fired after holding a press for 0.5 seconds. */
  onLongPress?: ((e: UiEvent) => void) | undefined;
  /** Fired when a pointer presses down on this control. */
  onPointerDown?: ((e: UiEvent) => void) | undefined;
  /** Fired when a pointer moves over this control. */
  onPointerMove?: ((e: UiEvent) => void) | undefined;
  /** Fired when focus enters this control. */
  onFocus?: ((e: UiEvent) => void) | undefined;
  /** Fired when focus leaves this control. */
  onBlur?: ((e: UiEvent) => void) | undefined;
  /** Input actions handled while this control has focus. */
  onAction?: HostProps["onAction"];
  /** Built-in UI sound event played on activation or open. */
  sound?: HostProps["sound"];
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/**
 * Bare interactive press target with zero visual chrome (no button plate, frame, padding, or min-height).
 * Use for slots, tiles, cards, world labels, and custom hit targets that supply their own visual surface.
 * Receives pointer input inside passive `SafeFrame` and `WorldAnchor` containers.
 *
 * Also known as: custom button, clickable area, tap target, card button, choice row, slot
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
      class={`flex-none pointer-events-auto focus-visible:outline-2 focus-visible:outline-focus/75 ${props.class ?? ""}`}
    />
  );
}
