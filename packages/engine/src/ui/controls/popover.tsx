import {
  Portal,
  Show,
  View,
  apiEvent,
  createDetails,
  createPopup,
  createSignal,
  untrack,
  useWorld,
  type ChangeDetails,
  type ChangeOptions,
  type ChangeReason,
  type Placement,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";

let nextPopoverId = 0;

/** Props accepted by `Popover`. */
export interface PopoverProps {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes for the popover surface. */
  label?: string | undefined;
  /** Controlled open state. */
  open?: boolean | undefined;
  /** Initial open state when uncontrolled. */
  defaultOpen?: boolean | undefined;
  /** Fired whenever the popover opens or closes. */
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
  /** Preferred placement relative to the trigger (default `"bottom-start"`). */
  placement?: Placement | undefined;
  /** Gap in CSS pixels between trigger and popover content (default `6`). */
  offset?: number | undefined;
  /** Automatically flips to the opposite side when viewport space runs out (default `true`). */
  flip?: boolean | undefined;
  /** Shifts along the cross axis to stay inside the viewport safe area (default `true`). */
  shift?: boolean | undefined;
  /** Matches the popover's minimum width to its trigger width (default `false`). */
  matchWidth?: boolean | undefined;
  /** Traps keyboard and gamepad focus inside the popover while open (default `true`). */
  modal?: boolean | undefined;
  /** Closes the popover when clicking outside (default `true`). */
  dismissOutside?: boolean | undefined;
  /** Closes the popover on Escape or `back` action (default `true`). */
  dismissBack?: boolean | undefined;
  /** Disables opening via the trigger. */
  disabled?: boolean | undefined;
  /** Interactive element that toggles the popover. */
  trigger: UiChild | (() => UiChild);
  /** Additional Tailwind utility classes applied to the outer wrapper. */
  class?: string | undefined;
  /** Additional Tailwind classes applied to the trigger wrapper. */
  triggerClass?: string | undefined;
  /** Additional Tailwind classes applied to the floating popover content panel. */
  contentClass?: string | undefined;
  /** Floating popover body content rendered when open. */
  children?: any;
}

/**
 * Anchored floating popover with focus trap, outside/Escape dismissal, and safe-area clamping.
 *
 * Also known as: flyout, callout, dropdown panel, floating panel
 */
export function Popover(props: PopoverProps): UiChild {
  const world = useWorld();
  const instanceId = untrack(() => props.id ?? `popover-${++nextPopoverId}`);
  const internalOpen = createSignal(untrack(() => props.open ?? props.defaultOpen ?? false));

  const disabled = () => props.disabled === true;
  const isOpen = () => (props.open !== undefined ? props.open === true : internalOpen());

  const setOpen = (next: boolean, why: ChangeOptions<string> = {}) => {
    if (next && disabled()) return false;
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

  const popup = createPopup({
    id: instanceId,
    open: isOpen,
    setOpen,
    modal: () => props.modal !== false,
    placement: () => props.placement ?? "bottom-start",
    offset: () => props.offset ?? 6,
    flip: () => props.flip !== false,
    shift: () => props.shift !== false,
    matchWidth: () => props.matchWidth === true,
    dismissOutside: () => props.dismissOutside !== false,
    dismissBack: () => props.dismissBack !== false,
  });

  const onAgent = (e: UiEvent) => {
    if (e.key === "open") popup.open({ reason: "imperative", source: "agent", event: e });
    else if (e.key === "close") popup.close({ reason: "imperative", source: "agent", event: e });
    else if (e.key === "toggle") popup.toggle({ reason: "trigger-press", source: "agent", event: e });
  };

  const renderTrigger = () => (typeof props.trigger === "function" ? props.trigger() : props.trigger);

  return (
    <View
      agentId={props.id}
      agentActions="open close toggle"
      onAgent={onAgent}
      class={`relative self-start ${props.class ?? ""}`}
    >
      <View
        {...popup.triggerProps()}
        class={`flex-none ${props.triggerClass ?? ""}`}
      >
        {renderTrigger()}
      </View>
      <Show when={isOpen()}>
        <Portal layer="popover">
          <Show when={props.dismissOutside !== false}>
            <View {...popup.outsideProps()} class="absolute inset-0 pointer-events-auto" />
          </Show>
          <View
            {...popup.contentProps()}
            role="dialog"
            label={props.label}
            class={`relative z-40 flex-col rounded-control backdrop-blur-md backdrop-saturate-150 bg-layer-1/92 border border-tint/15 surface-rim shadow-overlay p-3 text-fg pointer-events-auto transition duration-150 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:scale-95 ${props.contentClass ?? ""}`}
          >
            {props.children}
          </View>
        </Portal>
      </Show>
    </View>
  );
}
