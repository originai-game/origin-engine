import { View, usePart, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { StateFrames, useLit } from "./plate";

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
  /** Focuses this control when mounted; a string, again whenever it changes. */
  autofocus?: HostProps["autofocus"];
  /** The skin's part it is drawn with (default `pressable`, bare): its class and frame, with a frame for each state. A state is a variant on it (`data-lit:`, `data-pressed:`, `data-selected:`, `data-disabled:`) and in its children (`group-data-lit/part:`). */
  part?: string | undefined;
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
 * A press target with no look of its own: what a game's own controls are made of (slots, tiles, cards,
 * world labels). Give it a `part` and it takes that part's frame and states like any control of the engine.
 * Receives pointer input inside passive `SafeFrame` and `WorldAnchor` containers.
 *
 * Also known as: custom button, clickable area, tap target, card button, choice row, slot
 */
export function Pressable(props: PressableProps): UiChild {
  const look = usePart("pressable", () => props.part);
  const states = useLit(props);
  return (
    <View
      {...props}
      {...states.handlers}
      part={undefined}
      frame={look().frame}
      feedback={look().feedback}
      data-lit={states.lit() || undefined}
      data-selected={props.selected || undefined}
      data-disabled={props.disabled || undefined}
      agentId={props.id}
      role={props.role ?? "button"}
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      disabled={props.disabled}
      pressed={props.pressed}
      data-pressed={props.pressed || undefined}
      onPress={props.disabled ? undefined : props.onPress}
      class={`group/part relative flex-none pointer-events-auto ${look().class} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      {props.children}
    </View>
  );
}
