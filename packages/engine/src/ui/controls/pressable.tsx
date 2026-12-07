import { View, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";

export interface PressableProps extends HostProps {
  /** It cannot be pressed or focused; `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** A toggle that is on; `aria-pressed:` and `data-pressed:` styles apply. */
  pressed?: boolean | undefined;
  /** The current one of a set; `selected:` styles apply. */
  selected?: boolean | undefined;
  /** What a screen reader calls it when its content has no visible words. */
  label?: string | undefined;
  /** What pressing it does, read after its name. */
  description?: string | undefined;
  /** Current value text read by assistive technology. */
  valueText?: string | undefined;
  /** Assistive role (defaults to `"button"`). */
  role?: HostProps["role"];
  /** Node name used by tests and probes. */
  name?: string | undefined;
  /** Stable identifier. */
  id?: string | undefined;
  /** Tab order override; omitted uses tree order unless disabled. */
  tabIndex?: number | undefined;
  /** Takes focus once mounted. */
  autofocus?: boolean | undefined;
  /** Classes applied directly to the pressable view (no default button chrome). */
  class?: string | undefined;
  /** Fires on click, tap, or confirm action while focused (ignored while disabled). */
  onPress?: ((e: UiEvent) => void) | undefined;
  /** Fires on long press. */
  onLongPress?: ((e: UiEvent) => void) | undefined;
  /** Fires on pointer down. */
  onPointerDown?: ((e: UiEvent) => void) | undefined;
  /** Fires on pointer move. */
  onPointerMove?: ((e: UiEvent) => void) | undefined;
  /** Fires on focus. */
  onFocus?: ((e: UiEvent) => void) | undefined;
  /** Fires on blur. */
  onBlur?: ((e: UiEvent) => void) | undefined;
  /** Keyed input actions handled while focused. */
  onAction?: HostProps["onAction"];
  /** Sound played on activation. */
  sound?: HostProps["sound"];
  /** Pressable content. */
  children?: any;
}

/**
 * Bare interactive press target with zero visual chrome (no button plate, frame, padding or min-height).
 * Use for slots, tiles, cards, world labels, and custom hit targets that supply their own visual surface.
 *
 * Also known as: hit area, clickable view, interactive wrapper, unstyled button, press target.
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
      class={`@Layout.content focus-visible:@Focus.ring ${props.class ?? ""}`}
    />
  );
}
