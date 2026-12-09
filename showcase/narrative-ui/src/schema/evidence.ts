import { TableRow, defineComponent, list, str, u32 } from "@origingame/engine/schema";

/** One row of the evidence table: what it is, its bit in the Investigation masks and how the folio shows it. */
export const Evidence = defineComponent("Evidence", {
  kind: str(16),
  bit: u32(),
  carried: u32(),
  title: str(48),
  body: str(48),
  icon: str(64),
  /** How heavily it bears on the verdict. */
  bearing: u32(),
  /** The evidence row it opens (the vault key opens the sanctum's note). */
  opens: TableRow(),
  /** The archives it was traced to, rows of the archives table. */
  traces: list(TableRow(), 4),
});

/** One row of the archives table: a shelf of the archive and the evidence filed from it. */
export const Archive = defineComponent("Archive", {
  name: str(48),
  shelf: u32(),
  holds: TableRow(),
});
