import { type UiEvent } from "@origingame/engine/ui";
import { DataRows } from "./data-grid";

export interface DataListProps {
  class?: string | undefined;
  /** The rows, a keyed collection of { id, title, detail, value }. */
  rows?: ReadonlyArray<{ id: string; title: string; detail: string; value: string }>;
  /** Rows are on their way: a busy line instead of the empty one. */
  loading?: boolean;
  /** What an empty list says. */
  empty: string;
  /** What a loading list says. */
  busy: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * A HUD plate of rows: a name, its detail and its figure.
 */
export function DataList(props: DataListProps) {
  return (
    <DataRows kind="list" columns={[]} rows={(props.rows ?? []).map((r) => ({ id: r.id, cells: [
      { id: `${r.id}:title`, text: r.title, detail: r.detail, numeric: false },
      { id: `${r.id}:value`, text: r.value, numeric: true },
    ] }))} tracks="minmax(0, 1fr) auto" selected="" label="" error="" empty={props.empty} hint=""
      loading={props.loading === true && !(props.rows ?? []).length} busy={props.loading} busyText={props.busy} onChoose={(e, key) => props.onChoose?.(e, key)} class={props.class} />
  );
}

export const fixtures: Record<string, Partial<DataListProps>> = {
  default: {"loading":false,"empty":"Nothing here yet","busy":"Loading…","rows":[{"id":"a","title":"Copper ore","detail":"Mined in the north pit","value":"×12"},{"id":"b","title":"Silk","detail":"Bought in Harrow","value":"×3"}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"choose":"Open"} as const;
