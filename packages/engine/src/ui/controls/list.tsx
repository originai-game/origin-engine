import { For, Scroll, Text, View, createMemo, createVirtualizer, formatNumber, packClass, type UiEvent, type Virtualizer } from "@origingame/engine/ui";

export interface ListProps<T> {
  /** The items, in order: thousands cost what the rows in view cost. */
  each: readonly T[];
  /** Each row's height, CSS px: every row is this tall (a leaderboard's, an inventory's rows); below 1 counts as 1. */
  itemSize: number;
  /** Rows made beyond each end of the view, so a fast scroll shows no gap (default 4; below 0 counts as 0). */
  overscan?: number | undefined;
  /** A row's key, kept while it stays in view (default: an object's `id`, else its index for an object without one, else the item). */
  key?: ((item: T) => unknown) | undefined;
  /** What screen readers call it; none when absent. */
  label?: string | undefined;
  /** Classes of the document that uses it, on its scroll view: it fills what its parent gives it. */
  class?: string | undefined;
  /** One row: the item and its index in `each`. */
  children: (item: () => T, index: () => number) => any;
}

interface Placed<T> { item: T; at: number }

/**
 * Lets the player scroll through a long list of equal-height rows (a leaderboard, an inventory, a friends list), given the items and how to draw one row.
 * A long list that makes only the rows near its view (NSH's `List`): a
 * scroll view as tall as every row, whose rows in view, and `overscan`
 * more each way, exist and stand at their place; as it scrolls, rows that
 * leave the view go and those that come in are made. Its scroll view
 * draws its own bar (`Scrollbar.*`), and the keys scroll a focused row
 * into view as anywhere.
 *
 * Also known as: virtual list, virtualized list, scroll list, leaderboard list, recycler view, long list, infinite scroll.
 */
export function List<T>(props: ListProps<T>) {
  const virtual = createVirtualizer({ count: () => props.each.length, get size() { return Math.max(1, props.itemSize); }, get overscan() { return Math.max(0, props.overscan ?? 4); } });
  const rows = createMemo<Placed<T>[]>(() => {
    const { start, end } = virtual.range();
    const out: Placed<T>[] = [];
    for (let at = start; at < end; at++) out.push({ item: props.each[at]!, at });
    return out;
  });
  const key = (p: Placed<T>) => (props.key ? props.key(p.item) : itemKey(p.item, p.at));
  return (
    <Scroll
      role="list"
      label={props.label}
      class={`${props.class ?? ""}`}
      onScroll={virtual.onScroll}
    >
      <View class="relative w-full @Layout.content" style={{ height: `${virtual.total()}px` }}>
        <For each={rows()} key={key}>
          {(p) => (
            <View role="listitem" class="absolute inset-x-0" style={{ top: `${virtual.startOf(p().at)}px`, height: `${Math.max(1, props.itemSize)}px` }}>
              {props.children(() => p().item, () => p().at)}
            </View>
          )}
        </For>
      </View>
    </Scroll>
  );
}

export interface ListWindowProps<T> {
  /** The items, in order. */
  each: readonly T[];
  /** The list's `createVirtualizer`, fed the `onScroll` of the scroll view the items are in. */
  virtual: Virtualizer;
  /** An item's key, kept while it stays in view (default: an object's `id`, else its index for an object without one, else the item). */
  key?: ((item: T) => unknown) | undefined;
  /** One item, its index in `each`, and the `onLayout` its root takes so its row is measured. */
  children: (item: () => T, index: () => number, measure: (e: UiEvent) => void) => any;
}

/**
 * Lets the player scroll through thousands of items in a container the game lays out (a column, a grid of cards), given the items and the list's virtualizer.
 * The items of a long list that are near its view, in place of a `For`
 * inside the list's own container (a column, or a grid whose cells its
 * classes size): the items before and after them are a space of their
 * measured height each side, so the container scrolls as if all were made.
 * Rows take their size from their classes and are measured as laid out;
 * the `virtual`'s `size` is only a first estimate. The container is in the
 * scroll view whose `onScroll` is `virtual.onScroll`; when it is not the
 * scrolled content's first thing, it takes `onLayout={virtual.offset("list")}`.
 *
 * Also known as: virtual grid, windowed list, virtualized grid, lazy list, infinite scroll, recycler.
 */
export function ListWindow<T>(props: ListWindowProps<T>) {
  const rows = createMemo<Placed<T>[]>(() => {
    const { start, end } = props.virtual.range();
    const out: Placed<T>[] = [];
    for (let at = start; at < end; at++) out.push({ item: props.each[at]!, at });
    return out;
  });
  const key = (p: Placed<T>) => (props.key ? props.key(p.item) : itemKey(p.item, p.at));
  // A space of no height is not laid out, so the container's gap is not counted for it.
  const space = (px: number) => (px > 0 ? "col-span-full shrink-0 w-full pointer-events-none" : "hidden");
  return (
    <>
      <View class={space(props.virtual.range().padStart)} style={{ height: `${props.virtual.range().padStart}px` }} onLayout={props.virtual.lead} />
      <For each={rows()} key={key}>
        {(p) => props.children(() => p().item, () => p().at, props.virtual.measure(() => p().at))}
      </For>
      <View class={space(props.virtual.range().padEnd)} style={{ height: `${props.virtual.range().padEnd}px` }} />
    </>
  );
}

function itemKey(item: unknown, at: number): unknown {
  if (item !== null && typeof item === "object") {
    const id = (item as { id?: unknown }).id;
    if (id !== undefined && id !== null) return id;
  }
  return typeof item === "object" ? at : item;
}

const NAMES = ["Kaelen", "Mira_the_Bold", "Ashborn", "Nyx", "Torvald", "Seraphine", "Grimm", "Lumen", "Vex", "Oriel"];
const ROWS = Array.from({ length: 5000 }, (_, i) => ({ id: i, name: i === 3 ? "You" : `${NAMES[i % NAMES.length]}${i >= NAMES.length ? ` ${Math.floor(i / NAMES.length)}` : ""}`, score: 1_000_000 - i * 137, you: i === 3 }));

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<ListProps<(typeof ROWS)[number]>>> = {
  thousands: {
    each: ROWS,
    itemSize: 64,
    label: "Ranking",
    class: "w-pane-xs h-pane-sm",
    children: (r, i) => (
      <View class={`flex-row items-center gap-3 h-full px-4 ${packClass("Row", "frame", r().you ? "selected" : undefined)}`}>
        <Text class={`min-w-lg font-display text-2xl font-bold tabular-nums ${i() < 3 ? "text-gold" : "text-fg-muted"}`}>{`#${i() + 1}`}</Text>
        <Text class="@Layout.viewport truncate text-lg font-semibold">{r().name}</Text>
        <Text class="font-display text-lg font-bold tabular-nums">{formatNumber(r().score)}</Text>
      </View>
    ),
  },
};
