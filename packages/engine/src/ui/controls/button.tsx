import { Text, definePrimitive, type UiChild, type UiEvent } from "@origingame/engine/ui";

/** rune-kit's button variants; `quiet` is the old name of `ghost-muted`. */
export type ButtonVariant = "neutral" | "primary" | "danger" | "warning" | "outline" | "contrast" | "ghost" | "ghost-muted" | "ghost-faint" | "menu" | "menu-danger" | "quiet";

/** Each size's padding, gap and type; the pack scales height with density. */
const SIZE = {
  sm: "min-h-control-sm px-md gap-xs text-sm",
  md: "min-h-control px-lg gap-sm text-base",
  lg: "min-h-control-lg px-xl gap-sm text-lg",
};

/** The pack variant of a look: `neutral` is the plate's base, `quiet` is `ghost-muted`. */
export function buttonVariant(variant: ButtonVariant | undefined): string | undefined {
  return variant === "quiet" ? "ghost-muted" : variant === "neutral" ? undefined : variant;
}

export interface ButtonOptions {
  /**
   * The look, rune-kit's matrix: `neutral` (the default), `primary` (the
   * main action), `danger`, `warning`, `contrast` (the inverse of the
   * page), `outline` (a rim, no fill) and the ghosts `ghost`,
   * `ghost-muted` and `ghost-faint` (no plate until hovered). `quiet` is
   * `ghost-muted`. `menu` is a front-end menu entry (a main or pause
   * menu's row: type until it is the one, then filled in the accent) and
   * `menu-danger` one that ends something (Quit game). The pack dresses
   * each through `Button.plate.<variant>`.
   */
  variant?: ButtonVariant | undefined;
  /** Its padding and type: `sm`, `md` (the default) or `lg`. The pack's control sizes follow density; touch density keeps at least 44 px. */
  size?: "sm" | "md" | "lg" | undefined;
  /** `size="sm"`, its old name. */
  small?: boolean | undefined;
  /** Its action is running: screen readers say so, it shows the pack's spinner (`Button.spinner`) and `aria-busy:` styles apply. Presses still count; set `disabled` as well to refuse them. */
  busy?: boolean | undefined;
  /** Seconds a press or confirm must be held before it presses (hold-to-confirm); `onHold` hears the progress. */
  hold?: number | undefined;
  onPress?: ((e: UiEvent) => void) | undefined;
  /** The hold's progress, 0 to 1, in `e.value` ("0" when let go early). */
  onHold?: ((e: UiEvent) => void) | undefined;
}

/**
 * The button's primitive (ui-sdk's `buttonPrimitive`): `Root` (the plate,
 * role button, its size's padding and type) and `Spinner` (shown while
 * `busy`). A press, Enter, Space, `confirm`, a screen reader and the
 * probe's `activate` press it; with `hold`, og-ui-next presses it only
 * once held that long and reports the progress to `onHold`.
 */
export const ButtonPrimitive = definePrimitive({
  name: "Button",
  options: { variant: "string", size: "string", small: "boolean", busy: "boolean" },
  state: (o: ButtonOptions) => ({ busy: o.busy === true }),
  sync: (o) => ({ busy: o.busy === true }),
  api: () => ({}),
  slots: (slot) => ({
    root: slot<ButtonOptions>({
      pack: "plate",
      role: "button",
      focus: "self",
      class: (_s, p) => `flex-row items-center justify-center font-semibold transition-transform duration-control active:scale-press ${SIZE[p.props.size ?? (p.props.small ? "sm" : "md")]}`,
      variant: (_s, p) => buttonVariant(p.props.variant),
      attrs: (s) => ({ busy: s.busy || undefined }),
      variants: ["primary", "danger", "warning", "outline", "contrast", "ghost", "ghost-muted", "ghost-faint", "menu", "menu-danger"],
    }),
    spinner: slot({ present: (s) => s.busy }),
  }),
});

export interface ButtonProps extends ButtonOptions {
  /** A toggle that is on: screen readers say so, and `aria-pressed:` styles apply. */
  pressed?: boolean | undefined;
  /** The current one of a set (a tab, a page): screen readers say so, and `selected:` styles apply. */
  selected?: boolean | undefined;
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
  tabIndex?: number | undefined;
  /** It takes the focus once it shows (a menu's first choice, a dialog's safe one). */
  autofocus?: boolean | undefined;
  /** It took the focus (a menu entry takes its list's bar). */
  onFocus?: ((e: UiEvent) => void) | undefined;
  /** The pointer moved over it. */
  onPointerMove?: ((e: UiEvent) => void) | undefined;
  onLongPress?: ((e: UiEvent) => void) | undefined;
  onAction?: Record<string, (e: UiEvent) => void> | undefined;
  children?: any;
  [data: `data-${string}`]: unknown;
}

/**
 * A press target (NSH base's `Button`), the `ButtonPrimitive` dressed by
 * the pack: `Button.plate` and `Button.plate.<variant>` dress it, every
 * state included. Its content is a row, centred.
 */
export function Button(props: ButtonProps): UiChild {
  return (
    <ButtonPrimitive.Root {...props} data-pressed={props.pressed}>
      <ButtonPrimitive.Spinner />
      {props.children}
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
  warning: { variant: "warning", onPress: press, children: () => <Text>Spend 50</Text> },
  contrast: { variant: "contrast", onPress: press, children: () => <Text>Sign in</Text> },
  outline: { variant: "outline", onPress: press, children: () => <Text>Cancel</Text> },
  ghost: { variant: "ghost", onPress: press, children: () => <Text>Details</Text> },
  "ghost-muted": { variant: "ghost-muted", size: "sm", onPress: press, children: () => <Text>Later</Text> },
  "ghost-faint": { variant: "ghost-faint", size: "sm", onPress: press, children: () => <Text>Skip</Text> },
  large: { variant: "primary", size: "lg", onPress: press, children: () => <Text>Play</Text> },
  pressed: { pressed: true, onPress: press, children: () => <Text>Auto</Text> },
  busy: { variant: "primary", busy: true, onPress: press, children: () => <Text>Saving</Text> },
  disabled: { disabled: true, onPress: press, children: () => <Text>Locked</Text> },
};
