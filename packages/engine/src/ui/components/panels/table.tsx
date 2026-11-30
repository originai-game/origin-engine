import { type UiEvent } from "@origingame/engine/ui";
import { DataRows } from "./data-grid";

export interface TableProps {
  class?: string | undefined;
  /** The headings, a keyed collection of { id, label }. */
  columns: ReadonlyArray<{ id: string; label: string }>;
  /** The body's cells row by row, in column order. A press sends choose with the cell's id; its row field names the row. */
  cells: ReadonlyArray<{ id: string; row: string; text: string }>;
  /** The table's accessible name. */
  label: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * A HUD plate of plain rows: the first column a name, the others figures.
 */
export function Table(props: TableProps) {
  const rows = () => {
    const grouped = new Map<string, { id: string; cells: { id: string; text: string; numeric: boolean }[] }>();
    for (const cell of props.cells) {
      let row = grouped.get(cell.row);
      if (!row) { row = { id: cell.row, cells: [] }; grouped.set(cell.row, row); }
      row.cells.push({ id: cell.id, text: cell.text, numeric: row.cells.length > 0 });
    }
    return [...grouped.values()];
  };
  return (
    <DataRows kind="table" columns={props.columns.map((c, i) => ({ ...c, numeric: i > 0 }))} rows={rows()}
      tracks={["2fr", ...props.columns.slice(1).map(() => "1fr")].join(" ")} selected="" label={props.label}
      error="" empty="" hint="" onCellChoose={(e, key) => props.onChoose?.(e, key)} class={props.class} />
  );
}

export const fixtures: Record<string, Partial<TableProps>> = {
  default: {"label":"Standings","columns":[{"id":"n","label":"Team"},{"id":"w","label":"Won"},{"id":"p","label":"Points"}],"cells":[{"id":"r.n","row":"r","text":"Ravens"},{"id":"r.w","row":"r","text":"9"},{"id":"r.p","row":"r","text":"27"},{"id":"g.n","row":"g","text":"Gulls"},{"id":"g.w","row":"g","text":"7"},{"id":"g.p","row":"g","text":"21"}]},
  oneColumn: {
    label: "Teams", columns: [{ id: "team", label: "Team" }],
    cells: [{ id: "r.team", row: "r", text: "Ravens" }, { id: "g.team", row: "g", text: "Gulls" }],
  },
  twoColumns: {
    label: "Scores", columns: [{ id: "team", label: "Team" }, { id: "score", label: "Score" }],
    cells: [{ id: "r.team", row: "r", text: "Ravens" }, { id: "r.score", row: "r", text: "27" }, { id: "g.team", row: "g", text: "Gulls" }, { id: "g.score", row: "g", text: "21" }],
  },
  fiveColumns: {
    label: "League standings", columns: [{ id: "team", label: "Team" }, { id: "played", label: "Played" }, { id: "won", label: "Won" }, { id: "lost", label: "Lost" }, { id: "points", label: "Points" }],
    cells: [{ id: "r.team", row: "r", text: "Northern mountain Ravens" }, { id: "r.played", row: "r", text: "12" }, { id: "r.won", row: "r", text: "9" }, { id: "r.lost", row: "r", text: "3" }, { id: "r.points", row: "r", text: "27" }],
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"choose":"Open row"} as const;
