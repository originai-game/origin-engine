// Shared NULL-safe keyset pagination SQL builder (identical ASC NULLS FIRST / DESC NULLS LAST semantics on SQLite & Postgres).

export function buildKeysetCursorSql(
  columns: readonly string[],
  values: readonly unknown[],
  order: "asc" | "desc",
  qIdent: (name: string) => string,
  addParam: (value: unknown) => string,
  falseLiteral: "0" | "FALSE",
): string {
  const cmp = order === "asc" ? ">" : "<";
  const branches: string[] = [];
  for (let i = 0; i < columns.length; i++) {
    const parts: string[] = [];
    for (let j = 0; j < i; j++) {
      const vj = values[j]!;
      if (vj === null) parts.push(`${qIdent(columns[j]!)} IS NULL`);
      else parts.push(`${qIdent(columns[j]!)} = ${addParam(vj)}`);
    }
    const vi = values[i]!;
    const col = qIdent(columns[i]!);
    if (vi === null) {
      // ASC NULLS FIRST: non-null values follow NULL; DESC NULLS LAST: nothing follows NULL.
      if (order === "asc") parts.push(`${col} IS NOT NULL`);
      else continue;
    } else if (order === "desc") {
      // DESC NULLS LAST: NULL values sort after every non-null value.
      parts.push(`(${col} ${cmp} ${addParam(vi)} OR ${col} IS NULL)`);
    } else {
      parts.push(`${col} ${cmp} ${addParam(vi)}`);
    }
    branches.push(`(${parts.join(" AND ")})`);
  }
  return branches.length > 0 ? `(${branches.join(" OR ")})` : falseLiteral;
}
