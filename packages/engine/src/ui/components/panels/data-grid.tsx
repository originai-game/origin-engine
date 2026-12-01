import { For, Icon, Scroll, Show, Text, View, createVirtualizer, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button, type ButtonProps } from "../../controls/button";
import { ListWindow } from "../../controls/list";
import "./data-grid.en.strings.ts";

export interface DataGridProps {
  class?: string | undefined;
  /** The headings, a keyed collection of { id, label, numeric }: numeric columns align to the end in tabular figures. */
  columns: ReadonlyArray<{ id: string; label: string; numeric: boolean }>;
  /** The columns' widths as CSS grid tracks, one per column; empty shares the width equally. Tracks only apply to the wide presentation. */
  tracks: string;
  /** The rows, a keyed collection of { id, cells }: cells a keyed list of { id, text, numeric }, in the columns' order. */
  rows: ReadonlyArray<{ id: string; cells: ReadonlyArray<{ id: string; text: string; numeric: boolean }> }>;
  /** The id of the selected row; empty is none. */
  selected: string;
  /** What a screen reader calls the grid. */
  label: string;
  /** Rows are on their way: busy placeholder rows under the header. */
  loading?: boolean;
  /** An error to show with Retry instead of the rows; empty is none. */
  error: string;
  /** What an empty grid says; empty is Nothing here yet. */
  empty: string;
  /** A line under the empty message. */
  hint: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The retry event, with the row's key where it comes from a row. */
  onRetry?: (e: UiEvent, key?: string) => void;
}

/**
 * The HUD's smoked-glass plate: headings in small tracked capitals over
 * a faint rule, rows dense and plain so the data reads first, figures
 * condensed and tabular. The chosen row is washed in the accent from its
 * leading edge. In a narrow shell each row becomes a two-line card: the
 * first column and the last on one line, the rest as a caption under.
 * Reports choose (a row's key) and retry.
 *
 * Each row is its own plate; the chosen row's wash is one flat colour.
 */
export function DataGrid(props: DataGridProps) {
  return <DataRows {...props} />;
}

/** Semantic adapters share this renderer, including its responsive topology. */
export interface DataRowsProps extends DataGridProps {
  kind?: "grid" | "table" | "list" | undefined;
  busy?: boolean | undefined;
  busyText?: string | undefined;
  onCellChoose?: ((e: UiEvent, key: string) => void) | undefined;
  rows: ReadonlyArray<{ id: string; cells: ReadonlyArray<{ id: string; text: string; numeric: boolean; detail?: string | undefined }> }>;
}

export function DataRows(props: DataRowsProps) {
  const kind = () => props.kind ?? "grid";
  // Only the rows near the view are made; a row's height is its cells', so each is measured.
  const virtual = createVirtualizer({ count: () => props.rows.length, size: 44, overscan: 6 });
  const Row = (p: ButtonProps) => props.onCellChoose ? <View {...p} /> : <Button variant="ghost" {...p} />;
  const tracks = () => props.tracks || `repeat(${Math.max(1, props.columns.length)}, minmax(0, 1fr))`;
  // Tracks are game data, compiled as an ordinary wide class. Conditional
  // pack rules can change topology without fighting an inline declaration.
  const trackClass = () => `grid-cols-[${tracks().replace(/\s+/g, "_")}]`;
  const cells = (items: DataRowsProps["rows"][number]["cells"], header = false) => (
    <For each={items} key={(c) => c.id}>
      {(c, i) => (
        <View class="@Layout.text gap-xs data-numeric:items-end @max-md/data-rows:order-2 @max-md/data-rows:data-first:order-0 @max-md/data-rows:data-last:order-1 @max-md/data-rows:data-middle:col-span-full" data-numeric={c().numeric} data-first={i() === 0} data-last={i() === items.length - 1 && i() > 0} data-middle={i() > 0 && i() < items.length - 1} role={header ? "columnheader" : kind() === "grid" ? "gridcell" : kind() === "table" ? "cell" : undefined} label={header || kind() !== "list" ? c().text : undefined} onPress={!header && props.onCellChoose ? (e) => props.onCellChoose?.(e, c().id) : undefined}>
          <Show when={!header && kind() !== "list" && i() > 0}>
            <Text class="hidden @max-md/data-rows:flex w-max text-xs text-fg-muted">{props.columns[i()]?.label}</Text>
          </Show>
          <Text class="whitespace-normal data-numeric:whitespace-nowrap data-numeric:tabular-nums data-numeric:font-bold" data-numeric={c().numeric}>{c().text}</Text>
          <Show when={c().detail}><Text class="text-fg-muted whitespace-normal">{c().detail}</Text></Show>
        </View>
      )}
    </For>
  );
  const row = (items: DataRowsProps["rows"][number]["cells"], header = false) => (
    <View class={`w-full ${trackClass()} ${packClass("DataRows", "row")}`}>{cells(items, header)}</View>
  );
  return (
    <View class={`@container/data-rows @Layout.pane w-full gap-0 ${packClass("Panel", "frame", "flush")} ${props.class ?? ""}`} role={kind()} label={props.label} busy={props.busy ?? props.loading}>
      <Show when={kind() !== "list"}>
        <View class="@Layout.content border-b border-border-muted p-md text-xs font-semibold text-fg-muted @max-md/data-rows:hidden" role="row">
          {row(props.columns.map((c) => ({ id: c.id, text: c.label, numeric: c.numeric })), true)}
        </View>
      </Show>
      <Show when={props.loading} fallback={
          <Show when={props.error} fallback={
              <Show when={!props.rows.length} fallback={
                  <Scroll class="w-full" contentClass="gap-0 w-full" onScroll={virtual.onScroll}>
                    <ListWindow each={props.rows} virtual={virtual} key={(r) => r.id}>
                      {(r, _index, measure) => (
                      <Row onLayout={measure} class={`group/row relative w-full @Layout.content text-start border-b border-border-muted ${packClass("DataRows", "item")} ${r().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")}`} role={kind() === "list" ? "listitem" : "row"} label={r().cells.map((c) => c.text).join(", ")} selected={r().id === props.selected} onPress={(e) => props.onChoose?.(e, r().id)} data-selected={r().id === props.selected}>
                        <View class="absolute start-0 inset-y-0 w-indicator bg-hud-accent hidden group-data-selected/row:block" />
                        {row(r().cells)}
                      </Row>
                      )}
                    </ListWindow>
                  </Scroll>
              }>
                <View class={`w-full items-center p-6 gap-3`} role="status">
                  <View class={`@Layout.fill bg-well inset-ring-hairline inset-ring-border justify-center items-center gap-3 size-xl rounded-capsule`}>
                    <Icon class="size-icon-sm" name="bag" />
                  </View>
                  <Text class={`font-semibold text-lg text-fg text-center w-full`}>
                    {props.empty || t("component.data-grid.empty")}
                  </Text>
                  <Show when={props.hint}>
                    <Text class={`text-caption text-fg-muted text-center w-full`}>
                      {props.hint}
                    </Text>
                  </Show>
                </View>
              </Show>
          }>
            <View class={`w-full items-center p-6 gap-3`} role="alert" sound="error" label={props.error}>
              <View class={`@Layout.fill bg-danger text-danger-fg inset-ring-regular inset-ring-danger justify-center items-center gap-3 size-xl rounded-capsule`}>
                <Icon class="size-icon-xl text-danger-fg" name="close" />
              </View>
              <Text class={`font-semibold text-lg text-fg text-center w-full`}>
                {props.error}
              </Text>
              <Button variant="primary" onPress={(e) => props.onRetry?.(e)}>
                <Text class="whitespace-normal">{t("component.data-grid.retry")}</Text>
              </Button>
            </View>
          </Show>
      }>
        <View class="p-0 gap-0" role="status" label={props.busyText || t("component.data-grid.loading")}>
          <Text class="p-md text-fg-muted">{props.busyText || t("component.data-grid.loading")}</Text>
          <For each={[0, 1, 2, 3]}>{() => (
            <View class="w-full border-b border-border-muted py-sm px-md">
              <View class="relative bg-bg-subtle w-full h-icon-xs rounded-capsule overflow-hidden">
                <View class="absolute start-0 w-2/5 pointer-events-none bg-linear-to-r from-transparent via-border to-transparent inset-y-0 animate-shimmer" />
              </View>
            </View>
          )}</For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<DataGridProps>> = {
  default: {"label":"Inventory","tracks":"2fr 1fr 3.5rem 6rem","selected":"b","loading":false,"error":"","empty":"","hint":"","columns":[{"id":"name","label":"Item","numeric":false},{"id":"kind","label":"Type","numeric":false},{"id":"qty","label":"Qty","numeric":true},{"id":"value","label":"Value","numeric":true}],"rows":[{"id":"a","cells":[{"id":"name","text":"Ember Blade","numeric":false},{"id":"kind","text":"Weapon","numeric":false},{"id":"qty","text":"1","numeric":true},{"id":"value","text":"1,250","numeric":true}]},{"id":"b","cells":[{"id":"name","text":"Health Potion","numeric":false},{"id":"kind","text":"Consumable","numeric":false},{"id":"qty","text":"12","numeric":true},{"id":"value","text":"40","numeric":true}]},{"id":"c","cells":[{"id":"name","text":"Iron Shield","numeric":false},{"id":"kind","text":"Armour","numeric":false},{"id":"qty","text":"1","numeric":true},{"id":"value","text":"380","numeric":true}]},{"id":"d","cells":[{"id":"name","text":"Silver Key","numeric":false},{"id":"kind","text":"Quest","numeric":false},{"id":"qty","text":"2","numeric":true},{"id":"value","text":"0","numeric":true}]},{"id":"e","cells":[{"id":"name","text":"Moonstone","numeric":false},{"id":"kind","text":"Gem","numeric":false},{"id":"qty","text":"3","numeric":true},{"id":"value","text":"900","numeric":true}]}]},
  loading: {"label":"Inventory","tracks":"","selected":"","loading":true,"error":"","columns":[{"id":"name","label":"Item","numeric":false},{"id":"kind","label":"Type","numeric":false},{"id":"qty","label":"Qty","numeric":true},{"id":"value","label":"Value","numeric":true}],"rows":[]},
  error: {"label":"Inventory","tracks":"","selected":"","loading":false,"error":"The vault did not answer.","columns":[{"id":"name","label":"Item","numeric":false},{"id":"kind","label":"Type","numeric":false},{"id":"qty","label":"Qty","numeric":true},{"id":"value","label":"Value","numeric":true}],"rows":[]},
  empty: {"label":"Inventory","tracks":"","selected":"","loading":false,"error":"","empty":"The satchel holds nothing.","hint":"Fill it at the merchant.","columns":[{"id":"name","label":"Item","numeric":false},{"id":"kind","label":"Type","numeric":false},{"id":"qty","label":"Qty","numeric":true},{"id":"value","label":"Value","numeric":true}],"rows":[]},
  selected: {"label":"Inventory","tracks":"","selected":"a","loading":false,"error":"","columns":[{"id":"name","label":"Item","numeric":false},{"id":"kind","label":"Type","numeric":false},{"id":"qty","label":"Qty","numeric":true},{"id":"value","label":"Value","numeric":true}],"rows":[{"id":"a","cells":[{"id":"name","text":"Ember Blade","numeric":false},{"id":"kind","text":"Weapon","numeric":false},{"id":"qty","text":"1","numeric":true},{"id":"value","text":"1,250","numeric":true}]},{"id":"b","cells":[{"id":"name","text":"Health Potion","numeric":false},{"id":"kind","text":"Consumable","numeric":false},{"id":"qty","text":"12","numeric":true},{"id":"value","text":"40","numeric":true}]}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"choose":"Select","retry":"Retry"} as const;
