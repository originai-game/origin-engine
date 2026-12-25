import {
  View,
  apiEvent,
  createDetails,
  createEffect,
  createSignal,
  createPanViewport,
  untrack,
  usePart,
  useClock,
  useWorld,
  type ChangeDetails,
  type ChangeOptions,
  type ChangeReason,
  type UiChild,
  type PanViewportBounds,
  type PanViewportValue,
} from "@origingame/engine/ui";

/** Props accepted by `PanZoom`. */
export interface PanZoomProps {
  /** Controlled pan and zoom transform `{ x, y, zoom }`. */
  value?: PanViewportValue | undefined;
  /** Initial pan and zoom transform when uncontrolled (default `{ x: 0, y: 0, zoom: 1 }`). */
  defaultValue?: PanViewportValue | undefined;
  /** Minimum allowed zoom factor (default `0.25`). */
  minZoom?: number | undefined;
  /** Maximum allowed zoom factor (default `4`). */
  maxZoom?: number | undefined;
  /** Keyboard arrow pan distance in CSS pixels per step (default `48`). */
  step?: number | undefined;
  /** Optional content bounds used to clamp panning inside the viewport. */
  bounds?: PanViewportBounds | null | undefined;
  /** Exponential inertial coasting damping rate in `1/s` (`0` disables inertia, e.g. `8` coasts smoothly). */
  damping?: number | undefined;
  /** Fired whenever pan or zoom changes. */
  onValueChange?: ((value: PanViewportValue, details: ChangeDetails) => void) | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the outer clipping frame. */
  class?: string | undefined;
  /** The skin's part it is drawn with (default `pan-zoom`): its ground, and how it shows the focus. */
  part?: string | undefined;
  /** Additional Tailwind classes applied to the transformed inner content plane. */
  contentClass?: string | undefined;
  /** Pannable and zoomable content elements. */
  children?: any;
}

const DEFAULT_VP: PanViewportValue = { x: 0, y: 0, zoom: 1 };

/**
 * Interactive pan-and-zoom surface supporting drag pan, wheel/pinch focal zoom, bounds clamping, and deterministic inertia.
 *
 * Also known as: world map, zoomable map, pinch zoom, drag to pan, tech tree view, fullscreen map
 */
export function PanZoom(props: PanZoomProps): UiChild {
  const world = useWorld();
  const clock = useClock();
  const internal = createSignal<PanViewportValue>(untrack(() => props.value ?? props.defaultValue ?? DEFAULT_VP));

  const currentValue = () => (props.value !== undefined ? props.value : internal());
  const now = () => {
    const c = untrack(clock);
    return c.tick * c.dt;
  };

  const setValue = (next: PanViewportValue, why: ChangeOptions<string> = {}) => {
    const cur = untrack(currentValue);
    if (cur.x === next.x && cur.y === next.y && cur.zoom === next.zoom) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "drag") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "value"),
    });
    props.onValueChange?.(next, details);
    if (details.canceled) return false;
    if (props.value === undefined) internal.set(next);
    return true;
  };

  const look = usePart("pan-zoom", () => props.part);
  const vp = createPanViewport({
    value: currentValue,
    setValue,
    minZoom: () => props.minZoom ?? 0.25,
    maxZoom: () => props.maxZoom ?? 4,
    step: () => props.step ?? 48,
    bounds: () => props.bounds,
    damping: () => props.damping ?? 0,
    now,
  });

  // Subscribe to deterministic clock ticks ONLY while inertial coasting is active.
  let lastTick = -1;
  createEffect(() => {
    if (!vp.coasting()) {
      lastTick = -1;
      return;
    }
    const c = clock();
    if (c.tick === lastTick || c.dt <= 0) return;
    lastTick = c.tick;
    untrack(() => vp.tick(c.dt));
  });

  return (
    <View
      {...vp.frameProps()}
      role="region"
      agentId={props.id}
      agentActions="reset zoomIn zoomOut"
      onAgent={(e) => {
        if (e.key === "reset") vp.reset({ reason: "reset", source: "agent", event: e });
        else if (e.key === "zoomIn") vp.zoomBy(1.25, undefined, undefined, { reason: "step", source: "agent", event: e });
        else if (e.key === "zoomOut") vp.zoomBy(0.8, undefined, undefined, { reason: "step", source: "agent", event: e });
      }}
      label={props.label}
      class={`relative overflow-hidden select-none ${look().class} ${props.class ?? "w-full h-full"}`}
    >
      <View
        {...vp.contentProps()}
        class={`relative ${props.contentClass ?? ""}`}
      >
        {props.children}
      </View>
    </View>
  );
}
