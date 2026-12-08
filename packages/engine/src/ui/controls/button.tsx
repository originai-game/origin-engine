import { Icon, Show, Text, View, createSignal, omit, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";

export type ButtonVariant = "neutral" | "primary" | "danger" | "warning" | "outline" | "contrast" | "ghost" | "ghost-muted" | "ghost-faint";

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

const VARIANT: Record<ButtonVariant, string> = {
  neutral: "rounded-md bg-zinc-900/85 border border-white/15 text-zinc-100 surface-rim shadow-raise hover:bg-zinc-800/90 hover:border-white/25 hover:shadow-raise-hover active:translate-y-px data-pressed:bg-white/15 data-pressed:border-white/35 selected:bg-white/15 selected:border-white/35",
  primary: "rounded-md bg-zinc-100 border border-white/60 text-zinc-950 font-semibold surface-rim shadow-raise hover:bg-white hover:shadow-raise-hover active:translate-y-px data-pressed:bg-zinc-200 selected:bg-white",
  danger: "rounded-md bg-red-600/90 border border-red-400/40 text-white surface-rim shadow-raise hover:bg-red-500 hover:shadow-raise-hover active:translate-y-px data-pressed:bg-red-700",
  warning: "rounded-md bg-amber-600/90 border border-amber-400/40 text-zinc-950 font-semibold surface-rim shadow-raise hover:bg-amber-500 hover:shadow-raise-hover active:translate-y-px data-pressed:bg-amber-700",
  contrast: "rounded-md bg-zinc-100 border border-white/60 text-zinc-950 font-semibold surface-rim shadow-raise hover:bg-white hover:shadow-raise-hover active:translate-y-px",
  outline: "rounded-md bg-transparent border border-white/25 text-zinc-100 hover:bg-white/10 hover:border-white/40 active:translate-y-px data-pressed:bg-white/15 data-pressed:border-white/45 selected:bg-white/15",
  ghost: "rounded-md bg-transparent text-zinc-100 hover:bg-white/10 active:translate-y-px data-pressed:bg-white/15 selected:bg-white/15",
  "ghost-muted": "rounded-md bg-transparent text-zinc-300 hover:bg-white/10 hover:text-zinc-100 active:translate-y-px data-pressed:bg-white/15 data-pressed:text-zinc-50 selected:bg-white/15",
  "ghost-faint": "rounded-md bg-transparent text-zinc-400 hover:bg-white/5 hover:text-zinc-200 active:translate-y-px data-pressed:bg-white/10 data-pressed:text-zinc-100",
};

export interface ButtonOptions {
  /** Visual variant of the control. */
  variant?: ButtonVariant | undefined;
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
  /** Additional Tailwind classes for auto-wrapped text labels. */
  labelClass?: string | undefined;
  /** Additional Tailwind classes for leading and trailing icons. */
  iconClass?: string | undefined;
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

/** Button's own props: drawn by Button, never set on its host. */
const BUTTON_OWN_KEYS = [
  "id",
  "variant",
  "size",
  "leadingIcon",
  "trailingIcon",
  "action",
  "cost",
  "costIcon",
  "badge",
  "holdProgress",
  "labelClass",
  "iconClass",
] as const;

/** Dark-stage-ready interactive button with keyboard, pointer, gamepad, and hold support. */
export function Button(props: ButtonProps): UiChild {
  const iconClass = () => `${ICON_SIZE[props.size ?? "md"]} shrink-0 ${props.iconClass ?? ""}`;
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
    props.onBlur?.(e);
  };
  const glyphSize = () => (props.size === "sm" ? "sm" : props.size === "lg" ? "lg" : "md");
  // Evaluate `props.children` once per render pass to avoid leaking orphaned UiNodes.
  const renderChildren = () => {
    const ch = props.children;
    if (typeof ch === "string" || typeof ch === "number") {
      return <Text class={`truncate text-trim ${props.labelClass ?? ""}`}>{String(ch)}</Text>;
    }
    return ch;
  };
  const hostProps = omit(props, BUTTON_OWN_KEYS);
  return (
    <View
      {...hostProps}
      agentId={props.id}
      role={props.role ?? "button"}
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      busy={props.busy || undefined}
      class={`flex-none min-w-0 flex-row items-center justify-center font-medium tracking-wide transition duration-100 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-white/75 ${SIZE[props.size ?? "md"]} ${VARIANT[props.variant ?? "neutral"]} ${hasHold() ? "relative overflow-hidden" : ""} ${props.class ?? ""}`}
      onPress={props.onPress ? handlePress : undefined}
      onHold={hasHold() || props.onHold ? handleHold : undefined}
      onBlur={handleBlur}
      data-pressed={props.pressed || undefined}
      data-holding={holdShare() > 0 || undefined}
    >
      <Show when={hasHold() && holdShare() > 0}>
        <View
          class="absolute inset-0 origin-left rtl:origin-right pointer-events-none bg-white/20"
          scaleX={holdShare()}
        >
          <View class="absolute inset-x-0 bottom-0 h-0.5 bg-white/80" />
        </View>
      </Show>
      <Show when={props.busy}>
        <View class="size-4 rounded-full border-2 border-current border-t-transparent animate-spin shrink-0" />
      </Show>
      <Show when={props.action && !props.busy}>
        <InputGlyph action={props.action} size={glyphSize()} />
      </Show>
      <Show when={props.leadingIcon && !props.busy}>
        <Icon name={props.leadingIcon!} class={iconClass()} />
      </Show>
      {renderChildren()}
      <Show when={props.cost}>
        <View class="flex-row items-center gap-1 ps-2 ms-1 border-s border-white/15 text-sm font-mono opacity-90">
          <Show when={props.costIcon}>
            <Icon name={props.costIcon!} class="size-3.5 shrink-0" />
          </Show>
          <Text class="text-trim">{props.cost}</Text>
        </View>
      </Show>
      <Show when={props.badge}>
        <Text class="px-1.5 py-0.5 rounded text-xs font-semibold uppercase tracking-wider text-trim bg-white/15 text-zinc-100">{props.badge}</Text>
      </Show>
      <Show when={props.trailingIcon}>
        <Icon name={props.trailingIcon!} class={iconClass()} />
      </Show>
    </View>
  );
}
