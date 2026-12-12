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
  /** Its icon in the theme's icon set, drawn over its label in its sector. */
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
  /** Distance in CSS pixels from the wheel center to each sector node (default `100`). */
  radius?: number | undefined;
  /** Total diameter of the wheel box in CSS pixels (default `288`). */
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
  /** Additional Tailwind classes applied to the band the sectors stand on (its colour: `border-shade/70`). */
  ringClass?: string | undefined;
  /** Additional Tailwind classes applied to each sector's node (its icon and label). */
  itemClass?: string | undefined;
  /** Additional Tailwind classes applied to the centre, where the lit sector's label shows. */
  centerClass?: string | undefined;
}

/** The hairline between two sectors, as a share of a turn. */
const SEAM = 0.004;

/**
 * A wheel of choices: a band cut into one sector per item, the sector the
 * pointer or the stick points at lit with the accent and named at the
 * centre. A sector shows its icon over its label, wrapped to the band. Built on `createRadial`: pointer angle, stick hysteresis and
 * keyboard cycling pick the sector.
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

  const wheelSize = () => props.size ?? 288;
  const radius = () => props.radius ?? 100;
  // The angle one sector spans.
  const step = () => (2 * Math.PI) / Math.max(props.items.length, 1);
  // The band's width: the sectors' nodes stand on its middle.
  const band = () => Math.max(24, Math.min(wheelSize() / 2 - 8, (wheelSize() / 2 - radius()) * 2));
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
      <Text class="text-sm font-semibold tracking-wide text-fg-strong text-center text-shadow-sm" style={{ maxWidth: `${wheelSize() - 2 * band() - 20}px` }}>
        {active ? active.label : ""}
      </Text>
    );
  };

  return (
    <Show when={props.open !== false}>
      <View
        {...radial.wheelProps()}
        modal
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
        {/* The band the sectors stand on over the blurred scene, its two rims, a hairline between sectors, and the lit sector's arc. */}
        <View class="absolute inset-0 rounded-full backdrop-blur-md pointer-events-none" />
        <View class={`absolute inset-0 rounded-full border-layer-1/85 shadow-overlay pointer-events-none ${props.ringClass ?? ""}`} style={{ borderWidth: `${band()}px` }} />
        <View class="absolute inset-0 rounded-full border border-tint/30 pointer-events-none" />
        <View class="absolute rounded-full border border-tint/25 bg-shade/30 pointer-events-none" style={{ left: `${band()}px`, top: `${band()}px`, width: `${wheelSize() - 2 * band()}px`, height: `${wheelSize() - 2 * band()}px` }} />
        <For each={props.items} key={(it) => it.id}>
          {(_item, index) => (
            <View
              wipe={SEAM}
              wipeStart={(props.startAngle ?? 0) + (index() - 0.5) * step() - SEAM * Math.PI}
              class="absolute inset-0 rounded-full border-tint/25 pointer-events-none"
              style={{ borderWidth: `${band()}px` }}
            />
          )}
        </For>
        <Show when={highlighted() !== null && props.items.length > 0}>
          <View
            wipe={1 / Math.max(props.items.length, 1) - SEAM}
            wipeStart={(props.startAngle ?? 0) + ((highlighted() ?? 0) - 0.5) * step() + SEAM * Math.PI}
            class="absolute inset-0 rounded-full border-accent pointer-events-none"
            style={{ borderWidth: `${band()}px` }}
          />
        </Show>
        <View class={`relative z-10 flex items-center justify-center px-2 pointer-events-none ${props.centerClass ?? ""}`}>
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
                tabIndex={-1}
                label={item().label}
                disabled={item().disabled}
                style={pos()}
                class={`absolute -translate-x-1/2 -translate-y-1/2 flex-col items-center justify-center gap-1.5 min-w-14 min-h-14 text-fg-soft hover:text-fg-strong data-highlighted:text-accent-fg data-highlighted:text-shadow-none disabled:opacity-35 transition duration-100 ${props.itemClass ?? ""}`}
              >
                <Show
                  when={props.renderItem}
                  fallback={
                    <>
                      <Show when={item().icon}>
                        <Icon name={item().icon!} class="size-6 shrink-0" />
                      </Show>
                      <Text class="text-[11px] leading-tight font-semibold text-center" style={{ maxWidth: `${band() - 6}px` }}>{item().label}</Text>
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
