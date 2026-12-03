import { Portal, Scroll, Show, Text, createChange, createPopup, definePrimitive, type ChangeDetails, type Placement, type UiChild } from "@origingame/engine/ui";
import { Button } from "./button";
import { Checkbox } from "./checkbox";
import { popupBounds } from "./popup-bounds";

export interface PopoverOptions {
  /** Shown or not. Given, the game owns it: a press on the trigger reports `onOpenChange` with the next value, a press outside and `back` with false. Left out, the popover keeps its own. */
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  /** Where it stands by its trigger (default `"bottom-start"`). */
  placement?: Placement | undefined;
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The popover's primitive (ui-sdk's `popoverPrimitive`): `Root`, `Trigger`,
 * `Outside` and `Content` (mounted in a conditional popover `<Portal>` only
 * while open, auto-flipping via `createPopup`).
 */
export const PopoverPrimitive = definePrimitive({
  name: "Popover",
  options: { open: "boolean", defaultOpen: "boolean", placement: "string", onOpenChange: "callback" },
  state: (o: PopoverOptions) => ({ open: o.open ?? o.defaultOpen ?? false }),
  sync: (o) => (o.open === undefined ? {} : { open: o.open }),
  api: (ctx) => {
    const change = createChange(ctx);
    return {
      ...createPopup({
        id: ctx.id,
        open: () => ctx.store().open,
        setOpen: (open, why) => change("open", open, why),
        placement: () => ctx.options().placement ?? "bottom-start",
        offset: () => 8,
        flip: () => true,
        shift: () => true,
      }),
      bounds: popupBounds(),
    };
  },
  slots: (slot) => ({
    root: slot({ class: "relative self-start" }),
    trigger: slot({ class: "rounded-button", use: (api) => [api.trigger] }),
    outside: slot({ class: "pointer-events-auto", present: (s) => s.open, use: (api) => [api.outside] }),
    content: slot({
      pack: "frame",
      role: "dialog",
      class: "@Layout.pane z-40 overflow-hidden pointer-events-auto",
      present: (s) => s.open,
      use: (api) => [api.content, api.bounds],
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
 * Content by its trigger (NSH base's `Popover`: a filter, a quick detail),
 * mounted into a conditional popover `<Portal>` only while open.
 */
export function Popover(props: PopoverProps): UiChild {
  const inst = PopoverPrimitive.use(() => props);
  return inst.part("root", {
    id: props.id,
    class: props.class,
    get children() {
      return [
        inst.part("trigger", {
          get children() {
            return props.trigger;
          },
        }),
        <Show when={inst.state().open}>
          <Portal layer="popover">
            {() => [
              inst.part("outside"),
              inst.part("content", {
                label: props.label,
                get children() {
                  return <Scroll class="mask-scroll-y" contentClass="gap-2">{props.children}</Scroll>;
                },
              }),
            ]}
          </Portal>
        </Show>,
      ];
    },
  });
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
    children: () => [
      <Text class="font-display text-lg font-bold uppercase tracking-md">Show heroes</Text>,
      <Checkbox checked onCheckedChange={change}><Text>Owned only</Text></Checkbox>,
      <Checkbox onCheckedChange={change}><Text>Event rewards</Text></Checkbox>,
      <Checkbox indeterminate onCheckedChange={change}><Text>Max level (2 of 5)</Text></Checkbox>,
    ],
  },
};
