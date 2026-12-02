import { For, Icon, Show, Text, View, packClass, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";

export interface PaginationProps {
  class?: string | undefined;
  /** The page buttons, a keyed collection of { id, label, current }; a gap is { id, label: "…", gap: true }. */
  pages: ReadonlyArray<{ id: string; label: string; current?: boolean; gap?: boolean }>;
  /** The navigation's accessible name (Pages). */
  label: string;
  /** The first page is shown: Previous takes no press. */
  atStart?: boolean;
  /** The last page is shown: Next takes no press. */
  atEnd?: boolean;
  /** Previous's accessible name (Previous page); absent: the navigation's label. */
  previousLabel?: string | undefined;
  /** Next's accessible name (Next page); absent: the navigation's label. */
  nextLabel?: string | undefined;
  /** The next event, with the row's key where it comes from a row. */
  onNext?: (e: UiEvent, key?: string) => void;
  /** The page event, with the row's key where it comes from a row. */
  onPage?: (e: UiEvent, key?: string) => void;
  /** The previous event, with the row's key where it comes from a row. */
  onPrevious?: (e: UiEvent, key?: string) => void;
}

/**
 * A row of cut keys, the current page lit.
 */
export function Pagination(props: PaginationProps) {
  return (
    <View class={`@container/pagination flex-row flex-wrap items-center ${packClass("Pagination", "root")} max-w-full gap-xs ${props.class ?? ""}`} role="navigation" label={props.label}>
      <Button class={`min-w-control min-h-control p-0 ${packClass("Pagination", "step")}`} disabled={props.atStart} onPress={(e) => props.onPrevious?.(e)} label={props.previousLabel ?? props.label}>
        <Icon class="size-icon-sm rtl:-scale-x-100" name="chevronLeft" />
      </Button>
      <View class="flex-row flex-wrap items-center justify-center p-0 gap-1">
        <For each={props.pages}>
          {(p) => (
          <View class="">
            <Show when={p().gap}>
              <View class={`${packClass("Well", "frame")} p-0 min-w-control min-h-control items-center justify-center ${packClass("Pagination", "gap")}`} hidden>
                <Text class={packClass("Pagination", "gap-label")}>{p().label}</Text>
              </View>
            </Show>
            <Show when={!p().gap}>
              <Button variant={p().current ? "primary" : "neutral"} class={`min-w-control min-h-control ${packClass("Pagination", "page")}`} current={p().current === true} label={p().label} onPress={(e) => props.onPage?.(e, p().id)} data-current={p().current}>
                <Text class={packClass("Pagination", "page-number")}>{p().label}</Text>
              </Button>
            </Show>
          </View>
          )}
        </For>
      </View>
      <Button class={`min-w-control min-h-control p-0 ${packClass("Pagination", "step")}`} disabled={props.atEnd} onPress={(e) => props.onNext?.(e)} label={props.nextLabel ?? props.label}>
        <Icon class="size-icon-sm rtl:-scale-x-100" name="chevronRight" />
      </Button>
    </View>
  );
}

export const fixtures: Record<string, Partial<PaginationProps>> = {
  default: {"label":"Pages","atStart":false,"atEnd":false,"pages":[{"id":"1","label":"1","current":false},{"id":"2","label":"2","current":true},{"id":"3","label":"3","current":false},{"id":"gap","label":"…","gap":true},{"id":"9","label":"9","current":false}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"previous":"Previous page","next":"Next page","page":"Go to page"} as const;
