// Declarative database schema validation, snapshotting, and safe vs.
// destructive diff computation shared across SQLite and Postgres drivers.

import type { AnyColumnSpec, ColumnKind, DatabaseDef, IndexDef, TableDef } from "../../server-schema.ts";

const IDENT = /^[a-zA-Z_][a-zA-Z0-9_]{0,62}$/;
const RESERVED_PREFIX = "_og_";

export interface ColumnSnapshot {
  readonly name: string;
  readonly kind: ColumnKind;
  readonly primaryKey: boolean;
  readonly optional: boolean;
  readonly hasDefault: boolean;
  readonly default?: unknown;
}

export interface IndexSnapshot {
  readonly name: string;
  readonly fields: readonly string[];
  readonly unique: boolean;
}

export interface TableSnapshot {
  readonly name: string;
  readonly primaryKey: string;
  readonly columns: readonly ColumnSnapshot[];
  readonly indexes: readonly IndexSnapshot[];
}

export interface DatabaseSnapshot {
  readonly tables: Readonly<Record<string, TableSnapshot>>;
}

export type SchemaChange =
  | { readonly kind: "create_table"; readonly table: TableSnapshot }
  | { readonly kind: "add_column"; readonly table: string; readonly column: ColumnSnapshot }
  | { readonly kind: "create_index"; readonly table: string; readonly index: IndexSnapshot }
  | { readonly kind: "drop_index"; readonly table: string; readonly index: string }
  | { readonly kind: "drop_table"; readonly table: string }
  | { readonly kind: "drop_column"; readonly table: string; readonly column: string }
  | { readonly kind: "alter_column"; readonly table: string; readonly column: string; readonly reason: string };

export interface SchemaDiff {
  readonly safe: readonly SchemaChange[];
  readonly destructive: readonly SchemaChange[];
}

export function validateIdentifier(label: string, name: string): void {
  if (!IDENT.test(name)) {
    throw new Error(`${label} '${name}' must match /^[a-zA-Z_][a-zA-Z0-9_]{0,62}$/`);
  }
  if (name.startsWith(RESERVED_PREFIX)) {
    throw new Error(`${label} '${name}' uses engine-reserved prefix '${RESERVED_PREFIX}'`);
  }
}

export function primaryKeyOf(tableName: string, def: TableDef): { name: string; spec: AnyColumnSpec } {
  const pks: Array<{ name: string; spec: AnyColumnSpec }> = [];
  for (const [colName, spec] of Object.entries(def.columns)) {
    if (spec.primaryKey) pks.push({ name: colName, spec });
  }
  if (pks.length !== 1) {
    throw new Error(`table '${tableName}' must declare exactly one primary key column (found ${pks.length})`);
  }
  const pk = pks[0]!;
  if (pk.spec.optional) {
    throw new Error(`table '${tableName}'.${pk.name}: primary key column cannot be optional`);
  }
  if (pk.spec.$ogColumn === "json" || pk.spec.$ogColumn === "bytes" || pk.spec.$ogColumn === "bool" || pk.spec.$ogColumn === "f64") {
    throw new Error(`table '${tableName}'.${pk.name}: primary key column must be id, str, i32, u32, or int`);
  }
  return pk;
}

export function snapshotDatabase(db: DatabaseDef): DatabaseSnapshot {
  const tables: Record<string, TableSnapshot> = {};
  for (const [tableName, tableDef] of Object.entries(db.tables)) {
    validateIdentifier("table", tableName);
    const pk = primaryKeyOf(tableName, tableDef);
    const columns: ColumnSnapshot[] = [];
    for (const [colName, spec] of Object.entries(tableDef.columns)) {
      validateIdentifier(`table '${tableName}' column`, colName);
      columns.push({
        name: colName,
        kind: spec.$ogColumn,
        primaryKey: spec.primaryKey,
        optional: spec.optional,
        hasDefault: spec.hasDefault,
        ...(spec.hasDefault ? { default: spec.default } : {}),
      });
    }
    const seenIndexes = new Set<string>();
    const indexes: IndexSnapshot[] = [];
    for (const idx of tableDef.indexes as readonly IndexDef[]) {
      validateIdentifier(`table '${tableName}' index`, idx.name);
      if (seenIndexes.has(idx.name)) {
        throw new Error(`table '${tableName}': duplicate index '${idx.name}'`);
      }
      seenIndexes.add(idx.name);
      if (idx.fields.length === 0) {
        throw new Error(`table '${tableName}' index '${idx.name}' must list at least one column`);
      }
      for (const field of idx.fields) {
        const colSpec = tableDef.columns[field];
        if (!colSpec) {
          throw new Error(`table '${tableName}' index '${idx.name}' references unknown column '${field}'`);
        }
        if (colSpec.$ogColumn === "json" || colSpec.$ogColumn === "bytes") {
          throw new Error(`table '${tableName}' index '${idx.name}' cannot index ${colSpec.$ogColumn} column '${field}'`);
        }
      }
      indexes.push({ name: idx.name, fields: [...idx.fields], unique: idx.unique });
    }
    tables[tableName] = { name: tableName, primaryKey: pk.name, columns, indexes };
  }
  return { tables };
}

function sameIndex(a: IndexSnapshot, b: IndexSnapshot): boolean {
  return a.name === b.name && a.unique === b.unique && a.fields.length === b.fields.length && a.fields.every((f, i) => f === b.fields[i]);
}

export function diffSchema(previous: DatabaseSnapshot | null, next: DatabaseSnapshot): SchemaDiff {
  const safe: SchemaChange[] = [];
  const destructive: SchemaChange[] = [];
  const prevTables = previous?.tables ?? {};

  for (const [name, nextTable] of Object.entries(next.tables)) {
    const prevTable = prevTables[name];
    if (!prevTable) {
      safe.push({ kind: "create_table", table: nextTable });
      continue;
    }
    if (prevTable.primaryKey !== nextTable.primaryKey) {
      destructive.push({
        kind: "alter_column",
        table: name,
        column: nextTable.primaryKey,
        reason: `primary key changed from '${prevTable.primaryKey}' to '${nextTable.primaryKey}'`,
      });
    }
    const prevCols = new Map(prevTable.columns.map((c) => [c.name, c]));
    const nextCols = new Map(nextTable.columns.map((c) => [c.name, c]));

    for (const col of nextTable.columns) {
      const old = prevCols.get(col.name);
      if (!old) {
        if (col.optional || col.hasDefault) {
          safe.push({ kind: "add_column", table: name, column: col });
        } else {
          destructive.push({
            kind: "alter_column",
            table: name,
            column: col.name,
            reason: "adding a required column without default or optional",
          });
        }
      } else {
        if (old.kind !== col.kind) {
          destructive.push({
            kind: "alter_column",
            table: name,
            column: col.name,
            reason: `column kind changed from '${old.kind}' to '${col.kind}'`,
          });
        } else if (old.optional && !col.optional && !col.hasDefault) {
          destructive.push({
            kind: "alter_column",
            table: name,
            column: col.name,
            reason: "column narrowed from optional to required without default",
          });
        }
      }
    }
    for (const old of prevTable.columns) {
      if (!nextCols.has(old.name)) {
        destructive.push({ kind: "drop_column", table: name, column: old.name });
      }
    }

    const prevIdxs = new Map(prevTable.indexes.map((i) => [i.name, i]));
    const nextIdxs = new Map(nextTable.indexes.map((i) => [i.name, i]));
    for (const oldIdx of prevTable.indexes) {
      const nIdx = nextIdxs.get(oldIdx.name);
      if (!nIdx || !sameIndex(oldIdx, nIdx)) {
        safe.push({ kind: "drop_index", table: name, index: oldIdx.name });
      }
    }
    for (const newIdx of nextTable.indexes) {
      const oIdx = prevIdxs.get(newIdx.name);
      if (!oIdx || !sameIndex(oIdx, newIdx)) {
        safe.push({ kind: "create_index", table: name, index: newIdx });
      }
    }
  }

  for (const name of Object.keys(prevTables)) {
    if (!(name in next.tables)) {
      destructive.push({ kind: "drop_table", table: name });
    }
  }

  return { safe, destructive };
}

export function describeChange(c: SchemaChange): string {
  switch (c.kind) {
    case "create_table": return `create table ${c.table.name}`;
    case "add_column": return `add column ${c.table}.${c.column.name} (${c.column.kind})`;
    case "create_index": return `create${c.index.unique ? " unique" : ""} index ${c.table}.${c.index.name} (${c.index.fields.join(", ")})`;
    case "drop_index": return `drop index ${c.table}.${c.index}`;
    case "drop_table": return `drop table ${c.table}`;
    case "drop_column": return `drop column ${c.table}.${c.column}`;
    case "alter_column": return `alter column ${c.table}.${c.column}: ${c.reason}`;
  }
}
