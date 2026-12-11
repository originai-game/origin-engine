import {
  Portal,
  Show,
  Text,
  View,
  apiEvent,
  createDetails,
  createEffect,
  createPopup,
  createSignal,
  untrack,
  useClock,
  useWorld,
  type ChangeDetails,
  type ChangeOptions,
  type ChangeReason,
  type Placement,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";

let nextTooltipId = 0;

/** Shared placement, timing, and open-state options for `Tooltip`. */
export interface TooltipOptions {
  /** Preferred side and alignment relative to the trigger (default `"top"`). */
  placement?: Placement | undefined;
  /** Controlled open state. */
  open?: boolean | undefined;
  /** Initial open state when uncontrolled. */
  defaultOpen?: boolean | undefined;
  /** Hover delay in seconds before opening (default `0.4`). */
  delay?: number | undefined;
  /** Hover close delay in seconds after pointer leaves (default `0.1`, or `0.25` when interactive/pinned). */
  closeDelay?: number | undefined;
  /** Renders a directional pointer arrow toward the trigger (default `true`). */
  arrow?: boolean | undefined;
  /** Allows the pointer to move into the tooltip content without closing it. */
  interactive?: boolean | undefined;
  /** Keeps the tooltip open until explicitly dismissed outside or via Escape. */
  pinned?: boolean | undefined;
  /** Fired whenever the tooltip opens or closes. */
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

const FRAME_CLASS =
  "rounded-control backdrop-blur-md backdrop-saturate-150 bg-layer-1/92 border border-tint/15 surface-rim px-3 py-2 text-xs text-fg shadow-plate";

const ARROW_BASE =
  "absolute size-2 rotate-45 bg-layer-1/92 border border-tint/15 pointer-events-none hidden " +
  "group-data-side-top/tooltip:flex group-data-side-top/tooltip:top-full group-data-side-top/tooltip:left-1/2 group-data-side-top/tooltip:-translate-x-1/2 group-data-side-top/tooltip:-translate-y-1/2 group-data-side-top/tooltip:border-t-transparent group-data-side-top/tooltip:border-l-transparent " +
  "group-data-side-bottom/tooltip:flex group-data-side-bottom/tooltip:bottom-full group-data-side-bottom/tooltip:left-1/2 group-data-side-bottom/tooltip:-translate-x-1/2 group-data-side-bottom/tooltip:translate-y-1/2 group-data-side-bottom/tooltip:border-b-transparent group-data-side-bottom/tooltip:border-r-transparent " +
  "group-data-side-left/tooltip:flex group-data-side-left/tooltip:left-full group-data-side-left/tooltip:top-1/2 group-data-side-left/tooltip:-translate-x-1/2 group-data-side-left/tooltip:-translate-y-1/2 group-data-side-left/tooltip:border-l-transparent group-data-side-left/tooltip:border-b-transparent " +
  "group-data-side-right/tooltip:flex group-data-side-right/tooltip:right-full group-data-side-right/tooltip:top-1/2 group-data-side-right/tooltip:translate-x-1/2 group-data-side-right/tooltip:-translate-y-1/2 group-data-side-right/tooltip:border-r-transparent group-data-side-right/tooltip:border-t-transparent";

/** Props accepted by `Tooltip`. */
export interface TooltipProps extends TooltipOptions {
  /** Plain text tooltip content. */
  text?: string | undefined;
  /** Rich UI element tooltip content. */
  content?: UiChild | (() => UiChild) | undefined;
  /** Optional secondary comparison tooltip element. */
  compare?: UiChild | (() => UiChild) | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Additional Tailwind utility classes applied to the tooltip trigger wrapper. */
  class?: string | undefined;
  /** Additional Tailwind classes for the floating tooltip bubble surface. */
  contentClass?: string | undefined;
  /** Additional Tailwind classes for the directional tooltip arrow. */
  arrowClass?: string | undefined;
  /** Child UI elements rendered as the tooltip trigger. */
  children?: any;
}

/**
 * Hover- and focus-triggered floating tooltip with safe-area clamping and zero idle per-tick overhead.
 *
 * Also known as: hover text, hover hint, item tooltip
 */
export function Tooltip(props: TooltipProps): UiChild {
  const world = useWorld();
  const clock = useClock();
  const instanceId = untrack(() => props.id ?? `tooltip-${++nextTooltipId}`);
  const internalOpen = createSignal(untrack(() => props.pinned === true || (props.open ?? props.defaultOpen ?? false)));

  const isOpen = () => {
    if (props.pinned === true) return true;
    return props.open !== undefined ? props.open === true : internalOpen();
  };

  const setOpen = (next: boolean, why: ChangeOptions<string> = {}) => {
    if (!next && props.pinned === true && (why.reason === "trigger-hover" || why.reason === "focus-out")) {
      return false;
    }
    if (Object.is(isOpen(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "imperative") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "open"),
    });
    props.onOpenChange?.(next, details);
    if (details.canceled) return false;
    if (props.open === undefined) internalOpen.set(next);
    return true;
  };

  const now = () => {
    const c = untrack(clock);
    return c.tick * c.dt;
  };

  const popup = createPopup({
    id: instanceId,
    open: isOpen,
    setOpen,
    modal: () => false,
    placement: () => props.placement ?? "top",
    offset: () => 10,
    flip: () => true,
    shift: () => true,
    dismissOutside: () => props.pinned === true,
    dismissBack: () => true,
    hover: {
      get delay() {
        return props.delay ?? 0.4;
      },
      get closeDelay() {
        return props.closeDelay ?? (props.interactive === true || props.pinned === true ? 0.25 : 0.1);
      },
    },
    now,
  });

  // Subscribe to deterministic clock ticks ONLY while a hover open/close timer is actively pending.
  createEffect(() => {
    if (!popup.hoverPending()) return;
    clock();
    untrack(() => popup.tick());
  });

  const onAgent = (e: UiEvent) => {
    if (e.key === "dismiss") {
      popup.close({ reason: "imperative", source: "agent", event: e });
    }
  };

  const isInteractive = () => props.interactive === true || props.pinned === true;
  const hasCompare = () =>
    Object.prototype.hasOwnProperty.call(props, "compare") &&
    (typeof props.compare === "function" || props.compare !== undefined);

  const renderContent = () => {
    const c = props.content;
    if (c !== undefined) return typeof c === "function" ? c() : c;
    return <Text>{props.text ?? ""}</Text>;
  };

  const renderCompare = () => {
    const c = props.compare;
    return typeof c === "function" ? c() : c;
  };

  return (
    <View
      {...popup.triggerProps()}
      agentId={props.id}
      agentActions="dismiss"
      onAgent={onAgent}
      description={props.text}
      keys="Escape"
      onKey={(e) => {
        if (e.key === "Escape") popup.close({ reason: "back", source: "input", event: e });
      }}
      class={`relative self-start ${props.class ?? ""}`}
    >
      {props.children}
      <Show when={isOpen()}>
        <Portal layer="tooltip">
          <Show when={props.pinned === true}>
            <View {...popup.outsideProps()} class="absolute inset-0 pointer-events-auto" />
          </Show>
          <View
            {...popup.contentProps()}
            role="tooltip"
            data-interactive={isInteractive() || undefined}
            data-pinned={props.pinned === true || undefined}
            class={
              hasCompare()
                ? `group/tooltip relative z-50 overflow-visible max-w-[680px] flex-row items-start gap-2 transition duration-100 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 ${
                    isInteractive() ? "pointer-events-auto" : "pointer-events-none"
                  } ${props.contentClass ?? ""}`
                : `group/tooltip relative z-50 overflow-visible ${FRAME_CLASS} transition duration-100 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 ${
                    isInteractive() ? "pointer-events-auto" : "pointer-events-none"
                  } ${props.contentClass ?? ""}`
            }
          >
            <Show
              when={hasCompare()}
              fallback={
                <>
                  <Show when={props.arrow !== false}>
                    <View class={`${ARROW_BASE} ${props.arrowClass ?? ""}`} />
                  </Show>
                  {renderContent()}
                </>
              }
            >
              <View class={`relative ${FRAME_CLASS}`}>
                <Show when={props.arrow !== false}>
                  <View class={`${ARROW_BASE} ${props.arrowClass ?? ""}`} />
                </Show>
                {renderContent()}
              </View>
              <View class={`relative ${FRAME_CLASS}`}>{renderCompare()}</View>
            </Show>
          </View>
        </Portal>
      </Show>
    </View>
  );
}
