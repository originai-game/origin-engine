import { Icon, Portal, Show, Text, View, createChange, createEffect, createPopup, definePrimitive, packClass, untrack, useClock, type ChangeDetails, type Placement, type UiChild } from "@origingame/engine/ui";
import { popupBounds } from "./popup-bounds";

export interface TooltipOptions {
  /** Preferred placement relative to its trigger (`"top"` default; auto-flips to stay on screen). */
  placement?: Placement | undefined;
  /** Shown whatever the pointer does (a tutorial hint); otherwise follows hover & keyboard focus. */
  open?: boolean | undefined;
  /** Whether it starts shown when it keeps its own (no `open`). Default false. */
  defaultOpen?: boolean | undefined;
  /** Hover open delay in seconds of world time (default 0.4). */
  delay?: number | undefined;
  /** Hover close delay in seconds of world time (default 0.1; 0.25 when `interactive` or `pinned`). */
  closeDelay?: number | undefined;
  /** Render a directional arrow/beak via `Tooltip.arrow` (default true). */
  arrow?: boolean | undefined;
  /** Keep pointer events active inside the bubble so nested keyword links, buttons, or scrolling work. Default false. */
  interactive?: boolean | undefined;
  /** Pin the tooltip open for inspection (implies interactive; hover and focus leaving do not close it; dismissed via Escape, `back` or outside press). Default false. */
  pinned?: boolean | undefined;
  /** It asks to show or hide: the next value, and why (hover, focus, Escape, a press outside). */
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The tooltip's primitive on `<Portal layer="tooltip">` + `createPopup`:
 * supports hover delay/closeDelay on the deterministic world clock, auto-flip
 * across placements, Escape dismissal, interactive/pinned inspection,
 * side-by-side comparison cards, rich TSX content, and an arrow slot.
 */
export const TooltipPrimitive = definePrimitive({
  name: "Tooltip",
  options: { placement: "string", open: "boolean", defaultOpen: "boolean", delay: "number", closeDelay: "number", arrow: "boolean", interactive: "boolean", pinned: "boolean", onOpenChange: "callback" },
  state: (o: TooltipOptions) => ({ open: o.pinned === true || (o.open ?? o.defaultOpen ?? false) }),
  sync: (o) => (o.pinned === true ? { open: true } : o.open === undefined ? {} : { open: o.open === true }),
  api: (ctx) => {
    const change = createChange(ctx);
    const clock = useClock();
    const now = () => clock().tick * clock().dt;
    const popup = createPopup({
      id: ctx.id,
      open: () => ctx.store().open,
      setOpen: (open, why) => {
        if (!open && ctx.options().pinned === true && (why.reason === "trigger-hover" || why.reason === "focus-out")) {
          return false;
        }
        return change("open", open, why);
      },
      modal: () => false,
      placement: () => ctx.options().placement ?? "top",
      offset: () => 10,
      flip: () => true,
      shift: () => true,
      dismissOutside: () => ctx.options().pinned === true,
      dismissBack: () => true,
      hover: {
        get delay() { return ctx.options().delay ?? 0.4; },
        get closeDelay() {
          const o = ctx.options();
          return o.closeDelay ?? (o.interactive === true || o.pinned === true ? 0.25 : 0.1);
        },
      },
      now,
    });
    createEffect(() => {
      clock();
      untrack(() => popup.tick());
    });
    return {
      popup,
      bounds: popupBounds(),
      dismiss: () => popup.close({ reason: "imperative" }),
    };
  },
  slots: (slot) => ({
    root: slot({
      class: "relative self-start",
      keys: ["Escape"],
      use: (api) => [api.popup.trigger],
      on: {
        key: (e, c) => {
          if (e.key === "Escape") c.api.popup.close({ reason: "escape", event: e });
        },
      },
    }),
    outside: slot({ present: (s) => s.open, use: (api) => [api.popup.outside] }),
    bubble: slot({
      role: "tooltip",
      pack: "frame",
      class:
        "group/tooltip relative z-50 overflow-visible transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-instant " +
        "data-side-top:starting:translate-y-xs data-side-bottom:starting:-translate-y-xs data-side-left:starting:translate-x-xs data-side-right:starting:-translate-x-xs",
      present: (s) => s.open,
      use: (api) => [api.popup.content, api.bounds],
    }),
    arrow: slot({
      pack: "arrow",
      class:
        "absolute pointer-events-none hidden " +
        "group-data-side-top/tooltip:flex group-data-side-top/tooltip:top-full group-data-side-top/tooltip:left-1/2 group-data-side-top/tooltip:-translate-x-1/2 group-data-side-top/tooltip:-translate-y-1/2 " +
        "group-data-side-bottom/tooltip:flex group-data-side-bottom/tooltip:bottom-full group-data-side-bottom/tooltip:left-1/2 group-data-side-bottom/tooltip:-translate-x-1/2 group-data-side-bottom/tooltip:translate-y-1/2 " +
        "group-data-side-left/tooltip:flex group-data-side-left/tooltip:left-full group-data-side-left/tooltip:top-1/2 group-data-side-left/tooltip:-translate-x-1/2 group-data-side-left/tooltip:-translate-y-1/2 " +
        "group-data-side-right/tooltip:flex group-data-side-right/tooltip:right-full group-data-side-right/tooltip:top-1/2 group-data-side-right/tooltip:translate-x-1/2 group-data-side-right/tooltip:-translate-y-1/2",
    }),
  }),
  agent: { actions: ["dismiss"] },
});

export interface TooltipProps extends TooltipOptions {
  /** Plain text tooltip content (also used for accessible description). */
  text?: string | undefined;
  /** Rich TSX tooltip content (takes precedence over `text` when provided). */
  content?: UiChild | (() => UiChild) | undefined;
  /** Optional side-by-side comparison card after the main one (e.g. currently equipped item beside the hovered item); content or a function returning it. */
  compare?: UiChild | (() => UiChild) | undefined;
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** Classes after the trigger wrapper's own, on its root. Restyle the bubble through Tooltip.frame. */
  class?: string | undefined;
  /** The trigger: what the player hovers or focuses to see the tooltip. */
  children?: any;
}

/**
 * Explains to the player what something is while they hover or focus it (an ability, an item, a stat), given plain text or rich content, optionally beside a comparison.
 * A floating hint rendered on the `tooltip` portal layer via `createPopup`,
 * supporting hover delays, auto-flip placements, interactive/pinned inspection,
 * dual-card side-by-side `compare` slot, rich TSX content, and a pack-styled arrow.
 *
 * Also known as: hover tip, hint, info popup, item tooltip, comparison tooltip, flyout, help bubble.
 */
export function Tooltip(props: TooltipProps): UiChild {
  const inst = TooltipPrimitive.use(() => props);
  const isInteractive = () => props.interactive === true || props.pinned === true;
  const hasCompare = () => props.compare !== undefined;
  const renderContent = () => {
    if (props.content !== undefined) {
      return typeof props.content === "function" ? props.content() : props.content;
    }
    return <Text>{props.text ?? ""}</Text>;
  };
  const renderCompare = () => (typeof props.compare === "function" ? props.compare() : props.compare);
  return inst.part("root", {
    id: props.id,
    description: props.text,
    class: props.class,
    get children() {
      return [
        props.children,
        <Show when={inst.state().open}>
          <Portal layer="tooltip">
            {() => [
              <Show when={props.pinned === true}>{inst.part("outside")}</Show>,
              inst.part("bubble", {
                class: hasCompare()
                  ? `${isInteractive() ? "pointer-events-auto" : "pointer-events-none"} max-w-pane-lg flex-row items-start gap-sm bg-transparent bg-none p-0 shadow-none inset-shadow-none inset-ring-0 backdrop-blur-none`
                  : isInteractive()
                    ? "pointer-events-auto"
                    : "pointer-events-none",
                "data-interactive": isInteractive() || undefined,
                "data-pinned": props.pinned === true || undefined,
                get children() {
                  if (hasCompare()) {
                    return [
                      <View class={`relative ${packClass("Tooltip", "frame")}`}>
                        <Show when={props.arrow !== false}>{inst.part("arrow")}</Show>
                        {renderContent()}
                      </View>,
                      <View class={`relative ${packClass("Tooltip", "frame")}`}>
                        {renderCompare()}
                      </View>,
                    ];
                  }
                  return [
                    <Show when={props.arrow !== false}>
                      {inst.part("arrow")}
                    </Show>,
                    renderContent(),
                  ];
                },
              }),
            ]}
          </Portal>
        </Show>,
      ];
    },
  });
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
  rich: {
    open: true,
    placement: "top",
    content: () => (
      <View class="flex-col gap-xxs">
        <Text class="font-bold">Ember Strike</Text>
        <Text class="text-sm text-fg-muted">Deals 6 damage and applies 1 Burn.</Text>
      </View>
    ),
    children: () => <Icon name="fire" class={`size-icon-xl ${packClass("Tile", "face")}`} />,
  },
  compare: {
    open: true,
    pinned: true,
    placement: "bottom",
    content: () => (
      <View class="flex-col gap-xxs">
        <Text class="font-display text-sm uppercase text-accent-ink font-bold">Hovered</Text>
        <Text class="font-bold text-epic">Sunfire Blade</Text>
        <Text class="text-sm font-semibold text-success">+18 Attack · +8% Crit</Text>
      </View>
    ),
    compare: () => (
      <View class="flex-col gap-xxs">
        <Text class="font-display text-sm uppercase text-fg-muted font-bold">Equipped</Text>
        <Text class="font-bold text-rare">Iron Greatsword</Text>
        <Text class="text-sm text-fg-muted">12 Attack · 0% Crit</Text>
      </View>
    ),
    children: () => <Icon name="sword" class={`size-icon-xl ${packClass("Tile", "face")}`} />,
  },
};
