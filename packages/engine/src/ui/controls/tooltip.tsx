import { Portal, Show, Text, View, createChange, createEffect, createPopup, definePrimitive, untrack, useClock, type ChangeDetails, type Placement, type UiChild } from "@origingame/engine/ui";
import { popupBounds } from "./popup-bounds";

export interface TooltipOptions {
  placement?: Placement | undefined;
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  delay?: number | undefined;
  closeDelay?: number | undefined;
  arrow?: boolean | undefined;
  interactive?: boolean | undefined;
  pinned?: boolean | undefined;
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

const FRAME_CLASS = "rounded-md backdrop-blur-md backdrop-saturate-150 bg-zinc-950/92 border border-white/15 surface-rim px-3 py-2 text-xs text-zinc-100 shadow-plate";

const TooltipPrimitive = definePrimitive({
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
        key: (e, c) => { if (e.key === "Escape") c.api.popup.close({ reason: "escape", event: e }); },
      },
    }),
    outside: slot({ class: "absolute inset-0 pointer-events-auto", present: (s) => s.open, use: (api) => [api.popup.outside] }),
    bubble: slot({
      role: "tooltip",
      class:
        `group/tooltip relative z-50 overflow-visible ${FRAME_CLASS} transition duration-100 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0`,
      present: (s) => s.open,
      use: (api) => [api.popup.content, api.bounds],
    }),
    arrow: slot({
      class:
        "absolute size-2 rotate-45 bg-zinc-950/92 border border-white/15 pointer-events-none hidden " +
        "group-data-side-top/tooltip:flex group-data-side-top/tooltip:top-full group-data-side-top/tooltip:left-1/2 group-data-side-top/tooltip:-translate-x-1/2 group-data-side-top/tooltip:-translate-y-1/2 group-data-side-top/tooltip:border-t-transparent group-data-side-top/tooltip:border-l-transparent " +
        "group-data-side-bottom/tooltip:flex group-data-side-bottom/tooltip:bottom-full group-data-side-bottom/tooltip:left-1/2 group-data-side-bottom/tooltip:-translate-x-1/2 group-data-side-bottom/tooltip:translate-y-1/2 group-data-side-bottom/tooltip:border-b-transparent group-data-side-bottom/tooltip:border-r-transparent " +
        "group-data-side-left/tooltip:flex group-data-side-left/tooltip:left-full group-data-side-left/tooltip:top-1/2 group-data-side-left/tooltip:-translate-x-1/2 group-data-side-left/tooltip:-translate-y-1/2 group-data-side-left/tooltip:border-l-transparent group-data-side-left/tooltip:border-b-transparent " +
        "group-data-side-right/tooltip:flex group-data-side-right/tooltip:right-full group-data-side-right/tooltip:top-1/2 group-data-side-right/tooltip:translate-x-1/2 group-data-side-right/tooltip:-translate-y-1/2 group-data-side-right/tooltip:border-r-transparent group-data-side-right/tooltip:border-t-transparent",
    }),
  }),
  agent: { actions: ["dismiss"] },
});

export interface TooltipProps extends TooltipOptions {
  /** Plain text tooltip content. */
  text?: string | undefined;
  /** Rich UI element tooltip content. */
  content?: UiChild | (() => UiChild) | undefined;
  /** Optional secondary comparison tooltip element. */
  compare?: UiChild | (() => UiChild) | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/** Hover- and focus-triggered floating tooltip with viewport clamping. */
export function Tooltip(props: TooltipProps): UiChild {
  const inst = TooltipPrimitive.use(() => props);
  const isInteractive = () => props.interactive === true || props.pinned === true;
  const hasCompare = () => Object.prototype.hasOwnProperty.call(props, "compare") && (typeof props.compare === "function" || props.compare !== undefined);
  const renderContent = () => {
    const c = props.content;
    if (c !== undefined) {
      return typeof c === "function" ? c() : c;
    }
    return <Text>{props.text ?? ""}</Text>;
  };
  const renderCompare = () => {
    const c = props.compare;
    return typeof c === "function" ? c() : c;
  };
  return inst.part("root", {
    id: props.id,
    description: props.text,
    get children() {
      return [
        props.children,
        <Show when={inst.state().open}>
          <Portal layer="tooltip">
            {() => [
              <Show when={props.pinned === true}>{inst.part("outside")}</Show>,
              inst.part("bubble", {
                class: hasCompare()
                  ? `${isInteractive() ? "pointer-events-auto" : "pointer-events-none"} max-w-[680px] flex-row items-start gap-2 bg-transparent border-0 p-0 shadow-none backdrop-blur-none ${props.class ?? ""}`
                  : `${isInteractive() ? "pointer-events-auto" : "pointer-events-none"} ${props.class ?? ""}`,
                "data-interactive": isInteractive() || undefined,
                "data-pinned": props.pinned === true || undefined,
                get children() {
                  if (hasCompare()) {
                    return [
                      <View class={`relative ${FRAME_CLASS}`}>
                        <Show when={props.arrow !== false}>{inst.part("arrow")}</Show>
                        {renderContent()}
                      </View>,
                      <View class={`relative ${FRAME_CLASS}`}>
                        {renderCompare()}
                      </View>,
                    ];
                  }
                  return [
                    <Show when={props.arrow !== false}>{inst.part("arrow")}</Show>,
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
