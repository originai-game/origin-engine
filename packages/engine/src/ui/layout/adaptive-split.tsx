import { View, type UiChild } from "@origingame/engine/ui";
import { Grid, Stack } from "./flow";

export type AdaptiveSplitAt = "sm" | "md" | "lg" | "xl";
export type AdaptiveSplitProportion = "even" | "wide-start" | "wide-end" | "sidebar-start" | "sidebar-end";
export type AdaptiveSplitStackedRows = "content" | "start-fill" | "end-fill" | "equal";

export interface AdaptiveSplitProps {
  /** Container width breakpoint at which panes switch from stacked to side by side (`@sm`, `@md`, `@lg`, `@xl`). Default `"md"`. */
  at?: AdaptiveSplitAt | undefined;
  /** Column proportion when side by side. Default `"wide-start"`. */
  proportion?: AdaptiveSplitProportion | undefined;
  /** Row sizing when stacked below `at`. Default `"content"` (`grid-rows-[auto_auto]`) so neither pane is crushed to 0px. */
  stackedRows?: AdaptiveSplitStackedRows | undefined;
  /** Place `end` above `start` while stacked below `at`, preserving `start | end` side by side. */
  reverseWhenStacked?: boolean | undefined;
  /** Leading / top pane content. */
  start: () => UiChild;
  /** Trailing / bottom pane content. */
  end: () => UiChild;
  /** Extra classes on the `@container` wrapper. */
  class?: string | undefined;
  /** Extra classes on the inner grid. */
  gridClass?: string | undefined;
  /** Extra classes on the start pane. */
  startClass?: string | undefined;
  /** Extra classes on the end pane. */
  endClass?: string | undefined;
}

const SPLIT_GRID: Record<AdaptiveSplitAt, Record<AdaptiveSplitProportion, string>> = {
  sm: {
    even: "@sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]",
    "wide-start": "@sm:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]",
    "wide-end": "@sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]",
    "sidebar-start": "@sm:@Layout.labelled",
    "sidebar-end": "@sm:@Layout.trailing",
  },
  md: {
    even: "@md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]",
    "wide-start": "@md:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]",
    "wide-end": "@md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]",
    "sidebar-start": "@md:@Layout.labelled",
    "sidebar-end": "@md:@Layout.trailing",
  },
  lg: {
    even: "@lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]",
    "wide-start": "@lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]",
    "wide-end": "@lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]",
    "sidebar-start": "@lg:@Layout.labelled",
    "sidebar-end": "@lg:@Layout.trailing",
  },
  xl: {
    even: "@xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]",
    "wide-start": "@xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]",
    "wide-end": "@xl:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]",
    "sidebar-start": "@xl:@Layout.labelled",
    "sidebar-end": "@xl:@Layout.trailing",
  },
};

const STACKED_TRACKS: Record<AdaptiveSplitStackedRows, string> = {
  content: "grid-rows-[auto_auto]",
  "start-fill": "grid-rows-[minmax(0,1fr)_auto]",
  "end-fill": "grid-rows-[auto_minmax(0,1fr)]",
  equal: "grid-rows-[minmax(0,1fr)_minmax(0,1fr)]",
};

const WIDE_ROWS: Record<AdaptiveSplitAt, string> = {
  sm: "@sm:grid-rows-1",
  md: "@md:grid-rows-1",
  lg: "@lg:grid-rows-1",
  xl: "@xl:grid-rows-1",
};

const REVERSE_START: Record<AdaptiveSplitAt, string> = {
  sm: "order-2 @sm:order-1",
  md: "order-2 @md:order-1",
  lg: "order-2 @lg:order-1",
  xl: "order-2 @xl:order-1",
};

const REVERSE_END: Record<AdaptiveSplitAt, string> = {
  sm: "order-1 @sm:order-2",
  md: "order-1 @md:order-2",
  lg: "order-1 @lg:order-2",
  xl: "order-1 @xl:order-2",
};

/**
 * Container-query-driven two-pane layout (`@container`): stacks its panes in a
 * single column when narrow (defaulting to `grid-rows-[auto_auto]` so neither
 * pane collapses to 0px) and lays them side by side once its own container
 * crosses `at` (`@sm`, `@md`, `@lg`, `@xl`).
 */
export function AdaptiveSplit(props: AdaptiveSplitProps) {
  const at = () => props.at ?? "md";
  const grid = () => SPLIT_GRID[at()][props.proportion ?? "wide-start"];
  const rows = () => `${STACKED_TRACKS[props.stackedRows ?? "content"]} ${WIDE_ROWS[at()]}`;
  const startOrder = () => (props.reverseWhenStacked ? REVERSE_START[at()] : "");
  const endOrder = () => (props.reverseWhenStacked ? REVERSE_END[at()] : "");
  return (
    <View class={`@container @Layout.fill w-full ${props.class ?? ""}`}>
      <Grid class={`size-full @Layout.pane ${rows()} ${grid()} ${props.gridClass ?? ""}`}>
        <Stack class={`@Layout.pane gap-0 ${startOrder()} ${props.startClass ?? ""}`}>{props.start()}</Stack>
        <Stack class={`@Layout.pane gap-0 ${endOrder()} ${props.endClass ?? ""}`}>{props.end()}</Stack>
      </Grid>
    </View>
  );
}
