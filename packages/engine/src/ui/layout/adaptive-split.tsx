import { View, type UiChild } from "@origingame/engine/ui";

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
    "sidebar-start": "@sm:grid-cols-[auto_minmax(0,1fr)]",
    "sidebar-end": "@sm:grid-cols-[minmax(0,1fr)_auto]",
  },
  md: {
    even: "@md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]",
    "wide-start": "@md:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]",
    "wide-end": "@md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]",
    "sidebar-start": "@md:grid-cols-[auto_minmax(0,1fr)]",
    "sidebar-end": "@md:grid-cols-[minmax(0,1fr)_auto]",
  },
  lg: {
    even: "@lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]",
    "wide-start": "@lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]",
    "wide-end": "@lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]",
    "sidebar-start": "@lg:grid-cols-[auto_minmax(0,1fr)]",
    "sidebar-end": "@lg:grid-cols-[minmax(0,1fr)_auto]",
  },
  xl: {
    even: "@xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]",
    "wide-start": "@xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]",
    "wide-end": "@xl:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]",
    "sidebar-start": "@xl:grid-cols-[auto_minmax(0,1fr)]",
    "sidebar-end": "@xl:grid-cols-[minmax(0,1fr)_auto]",
  },
};

/**
 * Container-query-driven two-pane layout (`@container`): stacks its panes in a
 * single column when narrow and lays them side by side once its own container
 * crosses `at` (`@sm`, `@md`, `@lg`, `@xl`).
 */
export function AdaptiveSplit(props: AdaptiveSplitProps) {
  const grid = () => SPLIT_GRID[props.at ?? "md"][props.proportion ?? "wide-start"];
  return (
    <View class={`@container grow shrink basis-0 min-w-0 min-h-0 w-full ${props.class ?? ""}`}>
      <View class={`grid grid-cols-1 gap-4 size-full min-w-0 min-h-0 ${grid()} ${props.gridClass ?? ""}`}>
        <View class={`min-w-0 min-h-0 flex-col ${props.startClass ?? ""}`}>{props.start()}</View>
        <View class={`min-w-0 min-h-0 flex-col ${props.endClass ?? ""}`}>{props.end()}</View>
      </View>
    </View>
  );
}
