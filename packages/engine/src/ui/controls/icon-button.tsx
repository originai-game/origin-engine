import { Show, View, definePrimitive, packClass, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { buttonVariant, type ButtonVariant } from "./button";

const BOX = { sm: "size-control-sm", md: "size-control", lg: "size-control-lg" };
const ICON = { sm: "size-icon-sm", md: "size-icon", lg: "size-icon-lg" };

export interface IconButtonOptions {
  /** The look, as Button's: `ghost` (the default), `neutral`, `primary`, `danger`, `outline` … */
  variant?: ButtonVariant | undefined;
  /** `sm`, `md` (default) or `lg`: theme control and icon roles. Touch density keeps targets at least 44 px. */
  size?: "sm" | "md" | "lg" | undefined;
  /** Its action is running: the pack's spinner replaces the icon and blocks `onPress` by default. */
  busy?: boolean | undefined;
}

/**
 * The icon button's primitive: `Root` (a square press target, role
 * button, dressed as a Button's plate of its variant and then
 * `IconButton.frame`) and `Icon` (its glyph, sized by `size`), which the
 * pack's spinner replaces while `busy`.
 */
export const IconButtonPrimitive = definePrimitive({
  name: "IconButton",
  options: { variant: "string", size: "string", busy: "boolean" },
  state: (o: IconButtonOptions) => ({ busy: o.busy === true }),
  sync: (o) => ({ busy: o.busy === true }),
  api: () => ({}),
  slots: (slot) => ({
    root: slot<IconButtonOptions>({
      pack: "frame",
      role: "button",
      focus: "self",
      attrs: (s) => ({ busy: s.busy || undefined }),
      class: (_s, p) => `focus-visible:@Focus.ring flex-row items-center justify-center p-0 @Layout.content transition-transform duration-control active:scale-press ${BOX[p.props.size ?? "md"]} ${packClass("Button", "plate", buttonVariant(p.props.variant ?? "ghost"))}`,
    }),
    icon: slot<{ size?: "sm" | "md" | "lg" | undefined }>({
      render: "icon",
      present: (s) => !s.busy,
      class: (_s, p) => ICON[p.props.size ?? "md"],
    }),
  }),
});

export interface IconButtonProps extends IconButtonOptions, HostProps {
  /** What a screen reader calls it: required, since it has no words. */
  label: string;
  /** The atlas icon it shows (close, settings, play). */
  icon: string;
  /** A toggle that is on (mute, pin): screen readers say so, and `aria-pressed:` styles apply. Default false. */
  pressed?: boolean | undefined;
  /** It cannot be used: it refuses presses (sounding `error`) and the focus, and `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** What pressing it does, read after its name. */
  description?: string | undefined;
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** Classes after its own. */
  class?: string | undefined;
  /** It was pressed (a click, a tap, or confirm while focused), with the press event. Not called while `busy`. */
  onPress?: ((e: UiEvent) => void) | undefined;
}

/**
 * Lets the player trigger one action, or flip one setting, by pressing a square button that shows only an icon (close, settings, mute), named by `label`.
 * A square press target with only an icon (close, settings, mute): shares
 * press squash (`active:scale-press`) and `busy` press-guarding with `Button`.
 *
 * Also known as: icon only button, close button, settings button, tool button, round button, square button.
 */
export function IconButton(props: IconButtonProps): UiChild {
  const handlePress = (e: UiEvent) => {
    if (props.busy) return;
    props.onPress?.(e);
  };
  return (
    <IconButtonPrimitive.Root
      {...props}
      onPress={props.onPress ? handlePress : undefined}
      data-pressed={props.pressed}
    >
      <IconButtonPrimitive.Icon name={props.icon} size={props.size} />
      <Show when={props.busy}>
        <View class={packClass("Button", "spinner")} />
      </Show>
    </IconButtonPrimitive.Root>
  );
}

const press = () => {};

export const ground = "panel";

export const fixtures: Record<string, Partial<IconButtonProps>> = {
  primary: { label: "Play", icon: "play", variant: "primary", size: "lg", onPress: press },
  ghost: { label: "Close", icon: "close", onPress: press },
  neutral: { label: "Settings", icon: "gear", variant: "neutral", onPress: press },
  pressed: { label: "Mute", icon: "music", pressed: true, onPress: press },
  busy: { label: "Syncing", icon: "swap", variant: "neutral", busy: true, onPress: press },
  disabled: { label: "Locked", icon: "lock", disabled: true, onPress: press },
};
