import { Portal, Scroll, Text, createChange, createPopup, definePrimitive, type ChangeDetails, type UiChild } from "@origingame/engine/ui";
import { Button } from "./button";
import { popupBounds } from "./popup-bounds";

export interface PopoverOptions {
  /** Shown or not. Given, the game owns it: a press on the trigger reports `onOpenChange` with the next value, a press outside and `back` with false. Left out, the popover keeps its own. */
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  /** Where it stands by its trigger: `bottom` (the default) or `top`. */
  placement?: "bottom" | "top" | undefined;
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The popover's primitive (ui-sdk's `popoverPrimitive`): `Root` (the box
 * its trigger sits in), `Trigger` (a press toggles it; it says whether it
 * is expanded), `Outside` (a press outside closes it) and `Content` (role
 * dialog, modal, anchored to the trigger wherever it moves and kept inside
 * the screen; `back` closes it), on `createPopup`.
 */
export const PopoverPrimitive = definePrimitive({
  name: "Popover",
  options: { open: "boolean", defaultOpen: "boolean", placement: "string", onOpenChange: "callback" },
  state: (o: PopoverOptions) => ({ open: o.open ?? o.defaultOpen ?? false }),
  sync: (o) => (o.open === undefined ? {} : { open: o.open }),
  api: (ctx) => {
    const change = createChange(ctx);
    const top = () => ctx.options().placement === "top";
    return {
      ...createPopup({
        id: ctx.id,
        open: () => ctx.store().open,
        setOpen: (open, why) => change("open", open, why),
        placement: () => (top() ? "top" : "bottom"),
      }),
      top,
      bounds: popupBounds(),
    };
  },
  slots: (slot) => ({
    root: slot({ class: "relative self-start" }),
    trigger: slot({ class: "rounded-button", use: (api) => [api.trigger] }),
    outside: slot({ present: (s) => s.open, use: (api) => [api.outside] }),
    content: slot({
      pack: "frame",
      role: "dialog",
      class: "@Layout.pane z-40 overflow-hidden",
      present: (s) => s.open,
      use: (api) => [api.content, api.bounds],
      // A popover stands a little further off its trigger than a menu.
      attrs: (_s, p) => ({ class: p.api.top() ? "-translate-y-full -mt-2" : "mt-2" }),
    }),
  }),
  agent: { actions: ["open", "close", "toggle"] },
});

export interface PopoverProps extends PopoverOptions {
  /** A stable id: the probe's `#id`, and with no `open` its own state is checkpointed. */
  id?: string | undefined;
  /** What screen readers call it. */
  label?: string | undefined;
  /** Classes after the trigger wrapper's own, on its root. Restyle the popup through Popover.frame. */
  class?: string | undefined;
  /** What opens it: a control its presses go to. */
  trigger?: any;
  children?: any;
}

/**
 * Content by its trigger (NSH base's `Popover`: a filter, a quick
 * detail), the `PopoverPrimitive` dressed by the pack: the panel
 * (`Popover.frame`), which pops in by its own `starting:`.
 */
export function Popover(props: PopoverProps): UiChild {
  return (
    <PopoverPrimitive.Root open={props.open} defaultOpen={props.defaultOpen} placement={props.placement} onOpenChange={props.onOpenChange} id={props.id} class={props.class}>
      <PopoverPrimitive.Trigger>{props.trigger}</PopoverPrimitive.Trigger>
      <Portal layer="popover">
      <PopoverPrimitive.Outside />
      <PopoverPrimitive.Content label={props.label}>
        <Scroll contentClass="gap-2">{props.children}</Scroll>
      </PopoverPrimitive.Content>
      </Portal>
    </PopoverPrimitive.Root>
  );
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<PopoverProps>> = {
  default: {
    open: true,
    label: "Filter",
    onOpenChange: change,
    trigger: () => <Button variant="outline" size="sm"><Text>Filter</Text></Button>,
    children: () => [<Text class="font-semibold">Show</Text>, <Text class="text-fg-muted text-sm">Owned heroes only</Text>],
  },
};
