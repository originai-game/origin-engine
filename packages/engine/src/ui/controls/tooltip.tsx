import { Icon, Text, definePrimitive, type UiChild } from "@origingame/engine/ui";

export interface TooltipOptions {
  /** Where it stands: over its trigger (`top`, the default) or under it (`bottom`). */
  placement?: "top" | "bottom" | undefined;
  /** Shown whatever the pointer does (a tutorial's hint); otherwise it shows while the trigger is hovered or keyboard-focused. */
  open?: boolean | undefined;
}

/**
 * The tooltip's primitive (ui-sdk's `tooltipPrimitive`, its hover and
 * focus rule): `Root` (the trigger's box; its text describes the trigger
 * for screen readers) and `Bubble` (role tooltip, anchored over or under
 * the trigger and kept inside the screen). It shows while the pointer is
 * over the trigger or the keyboard's focus is in it (WAI-ARIA's tooltip),
 * and Escape dismisses it until the focus leaves.
 */
export const TooltipPrimitive = definePrimitive({
  name: "Tooltip",
  options: { placement: "string", open: "boolean" },
  state: (o: TooltipOptions) => ({ dismissed: false, open: o.open === true }),
  sync: (o) => ({ open: o.open === true }),
  api: (ctx) => ({ dismiss: () => ctx.store.set({ dismissed: true }), name: `${ctx.id}-trigger` }),
  slots: (slot) => ({
    root: slot({
      class: "group/tip relative self-start",
      keys: ["Escape"],
      attrs: (_s, p) => ({ name: p.api.name }),
      on: {
        key: (e, c) => {
          if (e.key === "Escape") c.store.set({ dismissed: true });
        },
        blur: (_e, c) => c.store.set({ dismissed: false }),
      },
    }),
    bubble: slot<TooltipOptions>({
      role: "tooltip",
      pack: "frame",
      class: "hidden z-50 pointer-events-none -translate-x-1/2 group-hover/tip:flex group-focus-within/tip:flex data-open:flex data-dismissed:hidden",
      attrs: (_s, p) => ({
        hidden: true,
        anchor: p.api.name,
        lift: [0.5, p.props.placement === "bottom" ? 1 : 0, 0],
        clamp: "edge",
        clampMargin: 8,
        class: p.props.placement === "bottom" ? "mt-1.5" : "-translate-y-full -mt-1.5",
      }),
      state: (s) => ({ open: s.open, dismissed: s.dismissed && !s.open }),
    }),
  }),
  agent: { actions: ["dismiss"] },
});

export interface TooltipProps extends TooltipOptions {
  /** What it says. */
  text: string;
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** Classes after the trigger wrapper's own, on its root. Restyle the bubble through Tooltip.frame. */
  class?: string | undefined;
  /** The trigger. */
  children?: any;
}

/**
 * A hint over its trigger (NSH base's `Tooltip`), the `TooltipPrimitive`
 * dressed by the pack: the bubble (`Tooltip.frame`) stands centred over
 * the trigger's box wherever it moves.
 */
export function Tooltip(props: TooltipProps): UiChild {
  return (
    <TooltipPrimitive.Root open={props.open} placement={props.placement} id={props.id} description={props.text} class={props.class}>
      {props.children}
      <TooltipPrimitive.Bubble placement={props.placement}>
        <Text>{props.text}</Text>
      </TooltipPrimitive.Bubble>
    </TooltipPrimitive.Root>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<TooltipProps>> = {
  default: {
    text: "Critical hits deal double damage",
    open: true,
    placement: "bottom",
    children: () => <Icon name="star" class="size-icon-xl" />,
  },
};
