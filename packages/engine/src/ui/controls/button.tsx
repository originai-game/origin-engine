import { Icon, Show, Text, View, createSignal, useDrives, usePart, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { StateFrames, useLit } from "./plate";

const SIZE = {
  sm: "min-h-8 px-3 py-1 gap-1.5 text-sm",
  md: "min-h-10 px-4 py-1.5 gap-2 text-base",
  lg: "min-h-12 px-6 py-2.5 gap-2.5 text-lg",
};

const ICON_SIZE = {
  sm: "size-3.5",
  md: "size-4",
  lg: "size-5",
};

export interface ButtonOptions {
  /** The skin's part it is drawn with (default `button`; the plain look has `button-primary`, `button-danger` and `button-quiet` too). Its class and frame are the plate, with a frame for each state; its pieces are `label`, `icon`, `cost`, `badge`, `spinner`, `hold` (the wash that fills while it is held) and `edge` (the line under that). */
  part?: string | undefined;
  /** Control size token (`sm`, `md`, `lg`). */
  size?: "sm" | "md" | "lg" | undefined;
  /** Displays a loading spinner and blocks activation while true. */
  busy?: boolean | undefined;
  /** Icon name rendered at the start of the button. */
  leadingIcon?: string | undefined;
  /** Icon name rendered at the end of the button. */
  trailingIcon?: string | undefined;
  /** Input action name whose active device glyph is rendered. */
  action?: string | undefined;
  /** Optional resource cost label rendered beside the button text. */
  cost?: string | undefined;
  /** Optional icon name rendered beside `cost`. */
  costIcon?: string | undefined;
  /** Optional counter or status badge displayed beside the button text. */
  badge?: string | undefined;
  /** Hold duration in seconds required before activation completes. */
  hold?: number | undefined;
  /** Controlled hold completion fraction (`0..1`) overriding internal hold progress. */
  holdProgress?: number | undefined;
  /** Fired when activated by pointer click, Enter, Space, or confirm action. */
  onPress?: ((e: UiEvent) => void) | undefined;
  /** Fired continuously with progress (`e.value` in `0..1`) while holding this button. */
  onHold?: ((e: UiEvent) => void) | undefined;
}

export interface ButtonProps extends ButtonOptions, HostProps {
  /** Toggle button pressed state. */
  pressed?: boolean | undefined;
  /** Whether this control is currently selected. */
  selected?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** Explicit ARIA role override. */
  role?: string | undefined;
  /** Stable control name for focus navigation (`focusNext*`). */
  name?: string | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Keyboard focus order index (`-1` removes from Tab order). */
  tabIndex?: number | undefined;
  /** Focuses this control automatically when mounted. */
  autofocus?: boolean | undefined;
  /** Fired when focus enters this control. */
  onFocus?: ((e: UiEvent) => void) | undefined;
  /** Fired when a pointer moves over this control. */
  onPointerMove?: ((e: UiEvent) => void) | undefined;
  /** Fired after holding a press for 0.5 seconds. */
  onLongPress?: ((e: UiEvent) => void) | undefined;
  /** Input actions handled while this control has focus. */
  onAction?: HostProps["onAction"];
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/**
 * Interactive button with keyboard, pointer, gamepad, and hold support.
 *
 * Also known as: push button, start button, play button, menu button, toggle button, buy button, confirm button, call to action
 */
export function Button(props: ButtonProps): UiChild {
  const look = usePart("button", () => props.part);
  useDrives(() => (props.onPress ? props.action : undefined));
  const states = useLit(props);
  const iconClass = () => `${ICON_SIZE[props.size ?? "md"]} shrink-0 ${look().piece("icon")}`;
  const liveHold = createSignal(0);
  const holdShare = () => {
    const p = props.holdProgress !== undefined ? props.holdProgress : liveHold();
    return Number.isFinite(p) ? Math.min(1, Math.max(0, p)) : 0;
  };
  const hasHold = () => (props.hold ?? 0) > 0 || props.holdProgress !== undefined;
  const handlePress = (e: UiEvent) => {
    if (props.busy) return;
    liveHold.set(0);
    props.onPress?.(e);
  };
  const handleHold = (e: UiEvent) => {
    const p = Math.min(1, Math.max(0, Number(e.value) || 0));
    liveHold.set(p >= 1 ? 0 : p);
    props.onHold?.(e);
  };
  const handleBlur = (e: UiEvent) => {
    if (liveHold() > 0) liveHold.set(0);
    states.handlers.onBlur?.(e);
  };
  const glyphSize = () => (props.size === "sm" ? "sm" : props.size === "lg" ? "lg" : "md");
  // Evaluate `props.children` once per render pass to avoid leaking orphaned UiNodes.
  const renderChildren = () => {
    const ch = props.children;
    if (typeof ch === "string" || typeof ch === "number") {
      return <Text class={`truncate text-trim ${look().piece("label")}`}>{String(ch)}</Text>;
    }
    return ch;
  };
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
      busy={props.busy || undefined}
      class={`group/part relative flex-none pointer-events-auto min-w-0 flex-row items-center justify-center ${SIZE[props.size ?? "md"]} ${look().class} ${hasHold() ? "overflow-hidden" : ""} ${props.class ?? ""}`}
      onPress={props.onPress ? handlePress : undefined}
      onHold={hasHold() || props.onHold ? handleHold : undefined}
      onBlur={handleBlur}
      data-pressed={props.pressed || undefined}
      data-holding={holdShare() > 0 || undefined}
    >
      <StateFrames look={look()} />
      <Show when={hasHold() && holdShare() > 0}>
        <View
          class={`absolute inset-0 origin-left rtl:origin-right pointer-events-none ${look().piece("hold")}`}
          scaleX={holdShare()}
        >
          <View class={`absolute inset-x-0 bottom-0 ${look().piece("edge")}`} />
        </View>
      </Show>
      <Show when={props.busy}>
        <View class={`size-4 animate-spin shrink-0 ${look().piece("spinner")}`} />
      </Show>
      <Show when={props.action && !props.busy}>
        <InputGlyph action={props.action} size={glyphSize()} />
      </Show>
      <Show when={props.leadingIcon && !props.busy}>
        <Icon name={props.leadingIcon!} class={iconClass()} />
      </Show>
      {renderChildren()}
      <Show when={props.cost}>
        <View class={`flex-row items-center gap-1 ${look().piece("cost")}`}>
          <Show when={props.costIcon}>
            <Icon name={props.costIcon!} class="size-3.5 shrink-0" />
          </Show>
          <Text class="text-trim">{props.cost}</Text>
        </View>
      </Show>
      <Show when={props.badge}>
        <Text class={`text-trim ${look().piece("badge")}`}>{props.badge}</Text>
      </Show>
      <Show when={props.trailingIcon}>
        <Icon name={props.trailingIcon!} class={iconClass()} />
      </Show>
    </View>
  );
}
