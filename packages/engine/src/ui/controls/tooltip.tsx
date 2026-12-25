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
  usePart,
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

const ARROW =
  "absolute pointer-events-none hidden " +
  "group-data-side-top/part:flex group-data-side-top/part:top-full group-data-side-top/part:left-1/2 group-data-side-top/part:-translate-x-1/2 group-data-side-top/part:-translate-y-1/2 " +
  "group-data-side-bottom/part:flex group-data-side-bottom/part:bottom-full group-data-side-bottom/part:left-1/2 group-data-side-bottom/part:-translate-x-1/2 group-data-side-bottom/part:translate-y-1/2 " +
  "group-data-side-left/part:flex group-data-side-left/part:left-full group-data-side-left/part:top-1/2 group-data-side-left/part:-translate-x-1/2 group-data-side-left/part:-translate-y-1/2 " +
  "group-data-side-right/part:flex group-data-side-right/part:right-full group-data-side-right/part:top-1/2 group-data-side-right/part:translate-x-1/2 group-data-side-right/part:-translate-y-1/2";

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
  /** The skin's part it is drawn with (default `tooltip`): its class and frame are the bubble, its piece `arrow` the point on it (none without it). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the tooltip trigger wrapper. */
  class?: string | undefined;
  /** Child UI elements rendered as the tooltip trigger. */
  children?: any;
}

/**
 * Hover- and focus-triggered floating tooltip with safe-area clamping and zero idle per-tick overhead.
 *
 * Also known as: hover text, hover hint, item tooltip
 */
export function Tooltip(props: TooltipProps): UiChild {
  const look = usePart("tooltip", () => props.part);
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
            frame={hasCompare() ? undefined : look().frame}
            class={`group/part relative z-50 overflow-visible ${hasCompare() ? "max-w-[680px] flex-row items-start gap-2" : look().class} ${isInteractive() ? "pointer-events-auto" : "pointer-events-none"}`}
          >
            <Show
              when={hasCompare()}
              fallback={
                <>
                  <Show when={props.arrow !== false && look().piece("arrow")}>
                    <View class={`${ARROW} ${look().piece("arrow")}`} />
                  </Show>
                  {renderContent()}
                </>
              }
            >
              <View frame={look().frame} feedback={look().feedback} class={`relative ${look().class}`}>
                <Show when={props.arrow !== false && look().piece("arrow")}>
                  <View class={`${ARROW} ${look().piece("arrow")}`} />
                </Show>
                {renderContent()}
              </View>
              <View frame={look().frame} feedback={look().feedback} class={`relative ${look().class}`}>{renderCompare()}</View>
            </Show>
          </View>
        </Portal>
      </Show>
    </View>
  );
}
