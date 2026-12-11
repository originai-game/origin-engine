import {
  For,
  Scroll,
  Show,
  View,
  createEffect,
  createMemo,
  createVirtualizer,
  untrack,
  type UiChild,
} from "@origingame/engine/ui";

/** Props accepted by `VirtualList`. */
export interface VirtualListProps<T> {
  /** Backing array of items to virtualize. */
  items: readonly T[];
  /** Estimated row height in CSS pixels before layout measurement refines it. */
  itemHeight: number;
  /** Number of extra rows rendered above and below the viewport (default `3`). */
  overscan?: number | undefined;
  /** Stable key extractor for each item (defaults to `item.id` or absolute index). */
  keyOf?: ((item: T, index: number) => unknown) | undefined;
  /** Reactive key identifying the backing dataset; changing it resets cached variable row heights. */
  datasetKey?: unknown;
  /** Programmatically scrolls the list to this item index whenever it changes. */
  scrollToIndex?: number | undefined;
  /** Alignment used when `scrollToIndex` jumps (`"start"`, `"center"`, `"end"`, or `"nearest"`). */
  scrollAlign?: "start" | "center" | "end" | "nearest" | undefined;
  /** Row renderer receiving reactive item and absolute index accessors. */
  renderItem: (item: () => T, index: () => number) => UiChild;
  /** Fallback element rendered when `items` is empty. */
  empty?: UiChild | (() => UiChild) | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the outer `<Scroll>` viewport. */
  class?: string | undefined;
  /** Additional Tailwind classes applied to the `<Scroll>` inner content container. */
  contentClass?: string | undefined;
  /** Additional Tailwind classes applied to each row wrapper. */
  itemClass?: string | undefined;
}

/**
 * High-performance windowed list built on `createVirtualizer` and native `<Scroll scrollTop>`.
 *
 * Also known as: long list, scrolling list, leaderboard rows, inventory list, transcript, backlog, recycled rows
 */
export function VirtualList<T>(props: VirtualListProps<T>): UiChild {
  const virt = createVirtualizer({
    count: () => props.items.length,
    size: untrack(() => props.itemHeight),
    overscan: untrack(() => props.overscan),
    datasetKey: () => props.datasetKey,
  });

  createEffect(() => {
    const idx = props.scrollToIndex;
    if (idx !== undefined && Number.isFinite(idx)) {
      untrack(() => virt.scrollToIndex(idx, props.scrollAlign ?? "nearest"));
    }
  });

  const visibleRows = createMemo(() => {
    const r = virt.range();
    const list = props.items;
    const out: Array<{ item: T; index: number; key: unknown }> = [];
    for (let i = r.start; i < r.end && i < list.length; i++) {
      const item = list[i]!;
      const k = props.keyOf
        ? props.keyOf(item, i)
        : item !== null && typeof item === "object" && "id" in (item as Record<string, unknown>)
          ? (item as Record<string, unknown>).id
          : i;
      out.push({ item, index: i, key: k });
    }
    return out;
  });

  const renderEmpty = () => (typeof props.empty === "function" ? props.empty() : props.empty);

  return (
    <Scroll
      {...virt.scrollerProps()}
      agentId={props.id}
      role="list"
      label={props.label}
      class={`min-h-0 ${props.class ?? "w-full h-full"}`}
      contentClass={`flex-col ${props.contentClass ?? ""}`}
    >
      <Show
        when={props.items.length > 0}
        fallback={renderEmpty()}
      >
        <Show when={virt.range().padStart > 0}>
          <View
            onLayout={virt.lead}
            class="flex-none w-full pointer-events-none"
            style={{ height: `${virt.range().padStart}px` }}
          />
        </Show>
        <For each={visibleRows()} key={(row) => row.key}>
          {(row) => (
            <View
              role="listitem"
              onLayout={virt.measure(() => row().index)}
              class={`flex-none w-full ${props.itemClass ?? ""}`}
            >
              {props.renderItem(
                () => row().item,
                () => row().index,
              )}
            </View>
          )}
        </For>
        <Show when={virt.range().padEnd > 0}>
          <View
            class="flex-none w-full pointer-events-none"
            style={{ height: `${virt.range().padEnd}px` }}
          />
        </Show>
      </Show>
    </Scroll>
  );
}
