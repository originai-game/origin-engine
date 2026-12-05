import { Icon, Show, Text, View, createSignal, definePrimitive, packClass, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";

/** rune-kit's button variants. */
export type ButtonVariant = "neutral" | "primary" | "danger" | "warning" | "outline" | "contrast" | "ghost" | "ghost-muted" | "ghost-faint";

/** Each size's padding, gap and type; the pack scales height with density. */
const SIZE = {
  sm: "min-h-control-sm px-md py-xs gap-xs text-sm",
  md: "min-h-control px-lg py-xs gap-sm text-base",
  lg: "min-h-control-lg px-xl py-sm gap-sm text-lg",
};

const ICON_SIZE = {
  sm: "size-icon-sm",
  md: "size-icon",
  lg: "size-icon-lg",
};

/** The pack variant of a look: `neutral` is the plate's base. */
export function buttonVariant(variant: ButtonVariant | undefined): string | undefined {
  return variant === "neutral" ? undefined : variant;
}

export interface ButtonOptions {
  /**
   * The look, rune-kit's matrix: `neutral` (the default), `primary` (the
   * main action), `danger`, `warning`, `contrast` (the inverse of the
   * page), `outline` (a rim, no fill) and the ghosts `ghost`,
   * `ghost-muted` and `ghost-faint` (no plate until hovered).
   * `menu` is a front-end menu entry and `menu-danger` one that ends something.
   */
  variant?: ButtonVariant | undefined;
  /** Its padding and type: `sm`, `md` (the default) or `lg`. The pack's control sizes follow density; touch density keeps at least 44 px. */
  size?: "sm" | "md" | "lg" | undefined;
  /** Its action is running: screen readers say so, it shows a single pack spinner (`Button.spinner`), `aria-busy:` styles apply, and `onPress` is blocked by default. */
  busy?: boolean | undefined;
  /** Optional leading atlas icon (replaced by spinner while `busy`). */
  leadingIcon?: string | undefined;
  /** Optional trailing atlas icon. */
  trailingIcon?: string | undefined;
  /** Optional input action whose binding glyph is shown inside the button (e.g. `"confirm"`, `"interact"`). */
  action?: string | undefined;
  /** What the action costs, as the game writes it ("1,200", "3 MP"), on an inlay after the label. */
  cost?: string | undefined;
  /** The currency's atlas icon before the cost (coin, gem). */
  costIcon?: string | undefined;
  /** A short tag at the trailing edge (NEW, x2), lit so it is seen. */
  badge?: string | undefined;
  /** Seconds a press or confirm must be held before it presses (hold-to-confirm); `onHold` hears the progress. 0 or absent: an ordinary press. */
  hold?: number | undefined;
  /** Optional controlled/preview hold progress, a 0..1 fraction drawn as a fill across it; driven automatically by `onHold` when omitted. */
  holdProgress?: number | undefined;
  /** It was pressed (a click, a tap, or confirm while focused); with `hold`, once the hold completes. Not called while `busy`. */
  onPress?: ((e: UiEvent) => void) | undefined;
  /** The hold's progress, 0 to 1, in `e.value` ("0" when let go early). */
  onHold?: ((e: UiEvent) => void) | undefined;
}

/**
 * The button's primitive (ui-sdk's `buttonPrimitive`): `Root` (the plate,
 * role button, its size's padding and type) and `Spinner` (shown while
 * `busy`).
 */
export const ButtonPrimitive = definePrimitive({
  name: "Button",
  options: { variant: "string", size: "string", busy: "boolean", leadingIcon: "string", trailingIcon: "string" },
  state: (o: ButtonOptions) => ({ busy: o.busy === true }),
  sync: (o) => ({ busy: o.busy === true }),
  api: () => ({}),
  slots: (slot) => ({
    root: slot<ButtonOptions>({
      pack: "plate",
      role: "button",
      focus: "self",
      class: (_s, p) => `@Layout.content min-w-0 focus-visible:@Focus.ring flex-row items-center justify-center font-semibold transition-transform duration-control active:scale-press ${SIZE[p.props.size ?? "md"]}`,
      variant: (_s, p) => buttonVariant(p.props.variant),
      attrs: (s) => ({ busy: s.busy || undefined }),
      variants: ["primary", "danger", "warning", "outline", "contrast", "ghost", "ghost-muted", "ghost-faint"],
    }),
    spinner: slot({ present: (s) => s.busy }),
  }),
});

export interface ButtonProps extends ButtonOptions, HostProps {
  /** A toggle that is on: screen readers say so, and `aria-pressed:` styles apply. Default false. */
  pressed?: boolean | undefined;
  /** The current one of a set (a tab, a page): screen readers say so, and `selected:` styles apply. */
  selected?: boolean | undefined;
  /** It cannot be used: it refuses presses (sounding `error`) and the focus, and `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** What a screen reader calls it when its content is not words (an icon). */
  label?: string | undefined;
  /** What pressing it does, read after its name. */
  description?: string | undefined;
  /** What it is for screen readers, when not a button (a tab, a menu item). */
  role?: string | undefined;
  /** Its node name, which tests and the probe find it by (Resume). */
  name?: string | undefined;
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** Classes of the document that uses it; they come after its own, so they win. */
  class?: string | undefined;
  /** Its place in the Tab order: positive goes first, 0 in tree order, negative is focused only by a press. Absent: a Tab stop in tree order. */
  tabIndex?: number | undefined;
  /** It takes the focus once it shows (a menu's first choice, a dialog's safe one). */
  autofocus?: boolean | undefined;
  /** It took the focus (a menu entry takes its list's bar). */
  onFocus?: ((e: UiEvent) => void) | undefined;
  /** The pointer moved over it. */
  onPointerMove?: ((e: UiEvent) => void) | undefined;
  /** A finger held still on it for 0.5 s; its release then presses nothing. `e.value` is its box. */
  onLongPress?: ((e: UiEvent) => void) | undefined;
  /** Input actions it answers while focused, by action name (`{ details: … }`); the event's `key` names the action. */
  onAction?: HostProps["onAction"];
  /** Its label: words (kept to one line, cut with an ellipsis) or any content. */
  children?: any;
}

/**
 * Lets the player trigger one action by pressing, clicking or confirming it, given its label and `onPress`; it can show a cost, a binding glyph or require a hold.
 * A press target (NSH base's `Button`), the `ButtonPrimitive` dressed by
 * the pack: `Button.plate` and `Button.plate.<variant>` dress it, every
 * state included. Blocks `onPress` while `busy`, supports structured
 * `leadingIcon`/`trailingIcon` slots, and protects string labels with `truncate`.
 *
 * Also known as: action button, cta, call to action, hold to confirm, buy button, menu button, press button.
 */
export function Button(props: ButtonProps): UiChild {
  const iconClass = () => `${ICON_SIZE[props.size ?? "md"]} @Layout.content`;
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
  const isPrimaryFill = () => props.variant === "primary" || props.variant === "contrast";
  const isFilledVariant = () => isPrimaryFill() || props.variant === "danger" || props.variant === "warning";
  const holdFillClass = () => {
    if (props.variant === "warning") return "bg-linear-to-r from-fx-sheen/15 to-fx-sheen/30";
    if (props.variant === "danger" || isPrimaryFill()) return "bg-fx-sheen/5";
    return "bg-linear-to-r from-accent-soft to-accent-surface";
  };
  const holdTopSheenClass = () =>
    isFilledVariant()
      ? "bg-linear-to-b from-fx-sheen/45 to-transparent"
      : "bg-linear-to-b from-accent/35 to-transparent";
  const holdBottomGlowClass = () =>
    isFilledVariant()
      ? "bg-linear-to-t from-fx-sheen/30 to-transparent"
      : "bg-linear-to-t from-accent/25 to-transparent";
  const holdEdgeClass = () => (isFilledVariant() ? "bg-fx-sheen/85" : "bg-accent");
  const holdBarClass = () => {
    if (props.variant === "danger") return "bg-danger-fill-fg";
    if (props.variant === "warning") return "bg-warn-fill-fg/80";
    if (isPrimaryFill()) return "bg-accent-fill-fg/80";
    return "bg-accent";
  };
  const glyphSize = () => (props.size === "sm" ? "sm" : props.size === "lg" ? "lg" : "md");
  return (
    <ButtonPrimitive.Root
      {...props}
      class={`${hasHold() ? "relative overflow-hidden" : ""} ${props.class ?? ""}`}
      onPress={props.onPress ? handlePress : undefined}
      onHold={hasHold() || props.onHold ? handleHold : undefined}
      onBlur={handleBlur}
      data-pressed={props.pressed}
      data-holding={holdShare() > 0 || undefined}
    >
      <Show when={hasHold() && holdShare() > 0}>
        <View
          class={`absolute inset-y-0 start-0 pointer-events-none ${holdFillClass()}`}
          style={{ width: `${holdShare() * 100}%` }}
        >
          <View class={`absolute inset-x-0 top-0 h-1/4 ${holdTopSheenClass()}`} />
          <View class={`absolute inset-x-0 bottom-0 h-1/4 ${holdBottomGlowClass()}`} />
          <View class={`absolute inset-y-0 end-0 w-line-thick ${holdEdgeClass()}`} />
          <View class={`absolute inset-x-0 bottom-0 h-indicator ${holdBarClass()}`} />
        </View>
      </Show>
      <ButtonPrimitive.Spinner />
      <Show when={props.action && !props.busy}>
        <InputGlyph class={packClass("Button", "glyph")} action={props.action} size={glyphSize()} />
      </Show>
      <Show when={props.leadingIcon && !props.busy}>
        <Icon name={props.leadingIcon!} class={iconClass()} />
      </Show>
      {typeof props.children === "string" || typeof props.children === "number" ? (
        <Text class="truncate">{String(props.children)}</Text>
      ) : (
        props.children
      )}
      <Show when={props.cost}>
        <View class={packClass("Button", "cost")}>
          <Show when={props.costIcon}>
            <Icon name={props.costIcon!} class={packClass("Button", "cost-icon")} />
          </Show>
          <Text>{props.cost}</Text>
        </View>
      </Show>
      <Show when={props.badge}>
        <Text class={packClass("Button", "badge")}>{props.badge}</Text>
      </Show>
      <Show when={props.trailingIcon}>
        <Icon name={props.trailingIcon!} class={iconClass()} />
      </Show>
    </ButtonPrimitive.Root>
  );
}

const press = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<ButtonProps>> = {
  default: { onPress: press, children: () => <Text>Continue</Text> },
  primary: { variant: "primary", onPress: press, children: () => <Text>Start</Text> },
  danger: { variant: "danger", onPress: press, children: () => <Text>Delete save</Text> },
  hold: { variant: "danger", hold: 1.2, holdProgress: 0.62, onPress: press, children: () => <Text>Hold to dismantle</Text> },
  action: { variant: "primary", action: "confirm", cost: "1,200", costIcon: "coin", onPress: press, children: () => <Text>Upgrade</Text> },
  "gem cost": { variant: "neutral", cost: "80", costIcon: "gem", onPress: press, children: () => <Text>Revive</Text> },
  badge: { variant: "neutral", badge: "New", onPress: press, children: () => <Text>Loadout</Text> },
  warning: { variant: "warning", onPress: press, children: () => <Text>Spend 50</Text> },
  contrast: { variant: "contrast", onPress: press, children: () => <Text>Sign in</Text> },
  outline: { variant: "outline", onPress: press, children: () => <Text>Cancel</Text> },
  ghost: { variant: "ghost", onPress: press, children: () => <Text>Details</Text> },
  "ghost-muted": { variant: "ghost-muted", size: "sm", onPress: press, children: () => <Text>Later</Text> },
  "ghost-faint": { variant: "ghost-faint", size: "sm", onPress: press, children: () => <Text>Skip</Text> },
  large: { variant: "primary", size: "lg", leadingIcon: "play", onPress: press, children: () => <Text>Play</Text> },
  pressed: { pressed: true, onPress: press, children: () => <Text>Auto</Text> },
  busy: { variant: "primary", busy: true, onPress: press, children: () => <Text>Saving</Text> },
  disabled: { disabled: true, onPress: press, children: () => <Text>Locked</Text> },
};
