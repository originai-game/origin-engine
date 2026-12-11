import {
  For,
  Icon,
  Show,
  Text,
  View,
  createEffect,
  createMemo,
  createRadial,
  createSignal,
  merge,
  untrack,
  type UiChild,
} from "@origingame/engine/ui";

/** One selectable sector entry in a `RadialMenu`. */
export interface RadialMenuItem {
  /** Unique identifier passed to `onPick`. */
  id: string;
  /** Accessible and visible label for this sector. */
  label: string;
  /** Optional icon name rendered in the sector node. */
  icon?: string | undefined;
  /** Disables selecting this sector. */
  disabled?: boolean | undefined;
}

/** Props accepted by `RadialMenu`. */
export interface RadialMenuProps {
  /** Ordered sectors placed clockwise around the ring. */
  items: readonly RadialMenuItem[];
  /** Controls visibility of the radial menu (default `true`). */
  open?: boolean | undefined;
  /** Distance in CSS pixels from the wheel center to each sector node (default `96`). */
  radius?: number | undefined;
  /** Total diameter of the wheel box in CSS pixels (default `260`). */
  size?: number | undefined;
  /** Starting angle in radians (`0` = 12 o'clock, clockwise; default `0`). */
  startAngle?: number | undefined;
  /** Stick dead-zone magnitude (`0..1`, default `0.35`; exit hysteresis applied automatically). */
  deadZone?: number | undefined;
  /** Optional live two-axis stick vector `[x, y]` (`y` up) driving sector selection. */
  stick?: readonly [number, number] | undefined;
  /** Picks the highlighted sector when the stick returns inside the dead-zone (default `true`). */
  pickOnRelease?: boolean | undefined;
  /** Fired when a sector is chosen by pointer, stick release, or keyboard Enter. */
  onPick: (id: string, index: number) => void;
  /** Fired whenever the highlighted sector index changes. */
  onHighlightChange?: ((index: number | null) => void) | undefined;
  /** Optional custom center content inside the ring hub. */
  center?: UiChild | (() => UiChild) | undefined;
  /** Optional custom renderer for each sector node. */
  renderItem?: ((item: () => RadialMenuItem, index: () => number, highlighted: () => boolean) => UiChild) | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the outer wheel container. */
  class?: string | undefined;
  /** Additional Tailwind classes applied to the circular ring backdrop. */
  ringClass?: string | undefined;
  /** Additional Tailwind classes applied to each sector item node. */
  itemClass?: string | undefined;
  /** Additional Tailwind classes applied to the center hub container. */
  centerClass?: string | undefined;
}

/**
 * Polar radial wheel menu built on `createRadial` with pointer angle selection, stick hysteresis, and keyboard cycling.
 *
 * Also known as: action wheel, weapon wheel, emote wheel, pie menu, ring menu
 */
export function RadialMenu(props: RadialMenuProps): UiChild {
  const highlighted = createSignal<number | null>(null);

  const setHighlighted = (index: number | null) => {
    if (untrack(highlighted) === index) return;
    highlighted.set(index);
    props.onHighlightChange?.(index);
  };

  const pickIndex = (index: number) => {
    const item = props.items[index];
    if (!item || item.disabled) return;
    props.onPick(item.id, index);
  };

  const radial = createRadial({
    count: () => props.items.length,
    highlighted,
    setHighlighted: (idx) => setHighlighted(idx),
    onPick: (idx) => pickIndex(idx),
    start: untrack(() => props.startAngle ?? 0),
    deadZone: untrack(() => props.deadZone ?? 0.35),
    pickOnRelease: untrack(() => props.pickOnRelease ?? true),
  });

  createEffect(() => {
    const st = props.stick;
    if (!st || props.open === false) return;
    untrack(() => radial.stick(st[0], st[1]));
  });

  const wheelSize = () => props.size ?? 260;
  const radius = () => props.radius ?? 96;
  const highlightedItem = () => {
    const idx = highlighted();
    return idx !== null ? props.items[idx] : undefined;
  };

  const renderCenter = () => {
    if (props.center !== undefined) {
      return typeof props.center === "function" ? props.center() : props.center;
    }
    const active = highlightedItem();
    return (
      <Text class="text-xs font-semibold tracking-wide text-fg text-center truncate max-w-20">
        {active ? active.label : ""}
      </Text>
    );
  };

  return (
    <Show when={props.open !== false}>
      <View
        {...radial.wheelProps()}
        agentId={props.id}
        agentActions="pick"
        onAgent={(e) => {
          if (e.key === "pick") {
            const idx = props.items.findIndex((it) => it.id === e.value || it.label.toLowerCase() === e.value.toLowerCase());
            if (idx >= 0) pickIndex(idx);
          }
        }}
        label={props.label}
        style={{ width: `${wheelSize()}px`, height: `${wheelSize()}px` }}
        class={`relative flex items-center justify-center select-none rounded-full focus-visible:outline-2 focus-visible:outline-focus/75 transition duration-150 ease-out starting:opacity-0 starting:scale-90 exit:opacity-0 exit:scale-90 ${props.class ?? ""}`}
      >
        <View
          class={`absolute inset-0 rounded-full backdrop-blur-md backdrop-saturate-125 bg-layer-1/78 border border-tint/15 surface-rim shadow-overlay pointer-events-none ${props.ringClass ?? ""}`}
        />
        <View
          class={`relative z-10 flex items-center justify-center size-20 rounded-full bg-layer-1/90 border border-tint/20 surface-rim px-2 pointer-events-none ${props.centerClass ?? ""}`}
        >
          {renderCenter()}
        </View>
        <For each={props.items} key={(it) => it.id}>
          {(item, index) => {
            const pos = () => {
              const [dx, dy] = radial.place(index(), radius());
              const half = wheelSize() / 2;
              return { left: `${half + dx}px`, top: `${half + dy}px` };
            };
            const isActive = () => highlighted() === index();
            return (
              <View
                {...merge(createMemo(() => radial.itemProps(index())))}
                label={item().label}
                disabled={item().disabled}
                style={pos()}
                class={`absolute -translate-x-1/2 -translate-y-1/2 flex-col items-center justify-center gap-1 min-w-14 min-h-14 px-2 py-1.5 rounded-full bg-layer-2/90 border border-tint/15 surface-rim text-fg-soft hover:border-tint/40 data-highlighted:bg-accent data-highlighted:text-accent-fg data-highlighted:border-accent-hover data-highlighted:scale-110 disabled:opacity-35 transition duration-100 ${props.itemClass ?? ""}`}
              >
                <Show
                  when={props.renderItem}
                  fallback={
                    <>
                      <Show when={item().icon}>
                        <Icon name={item().icon!} class="size-4 shrink-0" />
                      </Show>
                      <Text class="text-[11px] font-semibold whitespace-nowrap text-trim">{item().label}</Text>
                    </>
                  }
                >
                  {props.renderItem?.(item, index, isActive)}
                </Show>
              </View>
            );
          }}
        </For>
      </View>
    </Show>
  );
}
