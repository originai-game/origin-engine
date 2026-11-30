import { View, type UiChild } from "@origingame/engine/ui";
import { Grid, Stack } from "./flow";

export type AdaptiveSplitAt = "sm" | "md" | "lg" | "xl";
export type AdaptiveSplitProportion = "even" | "wide-start" | "wide-end" | "sidebar-start" | "sidebar-end";

export interface AdaptiveSplitProps {
  /** Container width breakpoint at which panes switch from stacked to side by side (`@sm`, `@md`, `@lg`, `@xl`). Default `"md"`. */
  at?: AdaptiveSplitAt | undefined;
  /** Column proportion when side by side. Default `"wide-start"`. */
  proportion?: AdaptiveSplitProportion | undefined;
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

const SPLIT_ROWS: Record<AdaptiveSplitAt, string> = {
  sm: "grid-rows-[minmax(0,1fr)_auto] @sm:grid-rows-1",
  md: "grid-rows-[minmax(0,1fr)_auto] @md:grid-rows-1",
  lg: "grid-rows-[minmax(0,1fr)_auto] @lg:grid-rows-1",
  xl: "grid-rows-[minmax(0,1fr)_auto] @xl:grid-rows-1",
};

/**
 * Container-query-driven two-pane layout (`@container`): stacks its panes in a
 * single column when narrow and lays them side by side once its own container
 * crosses `at` (`@sm`, `@md`, `@lg`, `@xl`).
 */
export function AdaptiveSplit(props: AdaptiveSplitProps) {
  const grid = () => SPLIT_GRID[props.at ?? "md"][props.proportion ?? "wide-start"];
  return (
    <View class={`@container @Layout.fill w-full ${props.class ?? ""}`}>
      <Grid class={`size-full @Layout.pane ${SPLIT_ROWS[props.at ?? "md"]} ${grid()} ${props.gridClass ?? ""}`}>
        <Stack class={`@Layout.pane gap-0 ${props.startClass ?? ""}`}>{props.start()}</Stack>
        <Stack class={`@Layout.pane gap-0 ${props.endClass ?? ""}`}>{props.end()}</Stack>
      </Grid>
    </View>
  );
}
