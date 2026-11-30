// Engine built-in SQLite storage driver over `bun:sqlite`:
// - File mode: WAL + synchronous=NORMAL + 1 serialized writer (BEGIN IMMEDIATE)
//   + N read-only connections for concurrent `query` execution without SQLITE_BUSY.
// - Memory mode (`:memory:`): isolated in-process DB for `og test`.
// - Declarative Schema Diff migration via `_og_schema`.
// - Built-in `_og_idempotency` and `_og_leases` engine metadata tables.

import { Database } from "bun:sqlite";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";
import type { AnyColumnSpec, ColumnKind, DatabaseDef, TableDef } from "../../server-schema.ts";
import { ServerError } from "../error.ts";
import {
  type ColumnSnapshot,
  type DatabaseSnapshot,
  type IndexSnapshot,
  type TableSnapshot,
  describeChange,
  diffSchema,
  primaryKeyOf,
  snapshotDatabase,
} from "./schema-diff.ts";
import {
  type CompiledIndexQuery,
  type PageResult,
  type StorageDriver,
  type StorageSchemaOptions,
  type StorageTxOps,
  decodeCursor,
  encodeCursor,
} from "./types.ts";

function qIdent(name: string): string {
  return `"${name.replace(/"/g, '""')}"`;
}

function sqliteType(kind: ColumnKind): string {
  switch (kind) {
    case "id":
    case "str":
    case "json":
      return "TEXT";
    case "bool":
    case "i32":
    case "u32":
    case "int":
      return "INTEGER";
    case "f64":
      return "REAL";
    case "bytes":
      return "BLOB";
  }
}

function sqliteDefaultLiteral(col: ColumnSnapshot): string {
  if (!col.hasDefault) return "";
  const v = col.default;
  if (v === null || v === undefined) return " DEFAULT NULL";
  if (col.kind === "json") {
    return ` DEFAULT '${JSON.stringify(v).replace(/'/g, "''")}'`;
  }
  if (typeof v === "boolean") return ` DEFAULT ${v ? 1 : 0}`;
  if (typeof v === "number") return ` DEFAULT ${v}`;
  if (typeof v === "string") return ` DEFAULT '${v.replace(/'/g, "''")}'`;
  return "";
}

function columnSql(col: ColumnSnapshot): string {
  const parts = [qIdent(col.name), sqliteType(col.kind)];
  if (col.primaryKey) parts.push("PRIMARY KEY");
  else if (!col.optional) parts.push("NOT NULL");
  const def = sqliteDefaultLiteral(col);
  if (def) parts.push(def.trim());
  return parts.join(" ");
}

function createIndexSql(tableName: string, idx: IndexSnapshot): string {
  const unique = idx.unique ? "UNIQUE " : "";
  const idxIdent = qIdent(`idx_${tableName}_${idx.name}`);
  const cols = idx.fields.map(qIdent).join(", ");
  return `CREATE ${unique}INDEX IF NOT EXISTS ${idxIdent} ON ${qIdent(tableName)} (${cols})`;
}

function dropIndexSql(tableName: string, idxName: string): string {
  return `DROP INDEX IF EXISTS ${qIdent(`idx_${tableName}_${idxName}`)}`;
}

function encodeCell(spec: AnyColumnSpec, value: unknown): string | number | Uint8Array | null {
  if (value === null || value === undefined) return null;
  switch (spec.$ogColumn) {
    case "bool":
      return value ? 1 : 0;
    case "json":
      return JSON.stringify(value);
    case "bytes":
      return value instanceof Uint8Array ? value : new Uint8Array(value as ArrayBuffer);
    default:
      return value as string | number;
  }
}

function decodeCell(spec: AnyColumnSpec, raw: unknown): unknown {
  if (raw === null || raw === undefined) return null;
  switch (spec.$ogColumn) {
    case "bool":
      return Boolean(raw);
    case "json":
      return typeof raw === "string" ? JSON.parse(raw) : raw;
    case "bytes":
      return raw instanceof Uint8Array ? new Uint8Array(raw) : new Uint8Array(raw as ArrayBuffer);
    default:
      return raw;
  }
}

function decodeRow(def: TableDef, raw: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const [colName, spec] of Object.entries(def.columns)) {
    out[colName] = decodeCell(spec, raw[colName]);
  }
  return out;
}

function mapSqliteError(err: unknown, context: string): never {
  const msg = err instanceof Error ? err.message : String(err);
  if (msg.includes("UNIQUE constraint failed") || msg.includes("PRIMARY KEY constraint failed")) {
    throw new ServerError("conflict", `${context}: ${msg}`);
  }
  throw new ServerError("failed", `${context}: ${msg}`);
}

function opSql(op: "eq" | "gt" | "gte" | "lt" | "lte"): string {
  switch (op) {
    case "eq": return "=";
    case "gt": return ">";
    case "gte": return ">=";
    case "lt": return "<";
    case "lte": return "<=";
  }
}

function cursorTupleCondition(
  columns: readonly string[],
  values: readonly (string | number | boolean | null)[],
  order: "asc" | "desc",
  params: unknown[],
): string {
  const cmp = order === "asc" ? ">" : "<";
  if (values.every((v) => v !== null)) {
    const lhs = `(${columns.map(qIdent).join(", ")})`;
    const rhs = `(${columns.map(() => "?").join(", ")})`;
    for (const v of values) params.push(typeof v === "boolean" ? (v ? 1 : 0) : v);
    return `${lhs} ${cmp} ${rhs}`;
  }
  // NULL-safe lexicographic expansion (SQLite orders NULLs first in ASC).
  const branches: string[] = [];
  for (let i = 0; i < columns.length; i++) {
    const parts: string[] = [];
    for (let j = 0; j < i; j++) {
      const vj = values[j]!;
      if (vj === null) parts.push(`${qIdent(columns[j]!)} IS NULL`);
      else {
        parts.push(`${qIdent(columns[j]!)} = ?`);
        params.push(typeof vj === "boolean" ? (vj ? 1 : 0) : vj);
      }
    }
    const vi = values[i]!;
    if (vi === null) {
      if (order === "asc") parts.push(`${qIdent(columns[i]!)} IS NOT NULL`);
      else continue;
    } else {
      parts.push(`${qIdent(columns[i]!)} ${cmp} ?`);
      params.push(typeof vi === "boolean" ? (vi ? 1 : 0) : vi);
    }
    branches.push(`(${parts.join(" AND ")})`);
  }
  return branches.length > 0 ? `(${branches.join(" OR ")})` : "0";
}

function createTableSql(table: TableSnapshot): string {
  const cols = table.columns.map(columnSql).join(", ");
  return `CREATE TABLE IF NOT EXISTS ${qIdent(table.name)} (${cols})`;
}

export interface SqliteDriverOptions {
  /** File path or `:memory:` (default). */
  readonly filename?: string;
  /** Number of read-only connections for file-backed databases (default 2). */
  readonly readers?: number;
}

export class SqliteStorageDriver implements StorageDriver {
  readonly kind = "sqlite" as const;
  readonly #filename: string;
  readonly #writer: Database;
  readonly #readers: Database[];
  #readerCursor = 0;
  #writeQueue: Promise<unknown> = Promise.resolve();
  #closed = false;

  constructor(options: SqliteDriverOptions = {}) {
    this.#filename = options.filename ?? ":memory:";
    const isMemory = this.#filename === ":memory:";
    if (!isMemory) {
      mkdirSync(dirname(this.#filename), { recursive: true });
    }
    this.#writer = new Database(this.#filename, { create: true, readwrite: true });
    if (!isMemory) {
      this.#writer.exec("PRAGMA journal_mode = WAL;");
      this.#writer.exec("PRAGMA synchronous = NORMAL;");
    }
    this.#writer.exec("PRAGMA foreign_keys = ON;");
    this.#writer.exec("PRAGMA busy_timeout = 5000;");
    this.#writer.exec("PRAGMA temp_store = MEMORY;");
    this.#writer.exec("PRAGMA cache_size = -64000;");

    this.#writer.exec(`
      CREATE TABLE IF NOT EXISTS "_og_schema" (
        "id" INTEGER PRIMARY KEY CHECK ("id" = 1),
        "snapshot" TEXT NOT NULL
      );
      CREATE TABLE IF NOT EXISTS "_og_idempotency" (
        "player_id" TEXT NOT NULL,
        "key" TEXT NOT NULL,
        "payload" BLOB NOT NULL,
        "expires_at" INTEGER NOT NULL,
        PRIMARY KEY ("player_id", "key")
      );
      CREATE INDEX IF NOT EXISTS "idx_og_idempotency_exp" ON "_og_idempotency" ("expires_at");
      CREATE TABLE IF NOT EXISTS "_og_leases" (
        "name" TEXT PRIMARY KEY,
        "holder" TEXT NOT NULL,
        "expires_at" INTEGER NOT NULL
      );
    `);

    this.#readers = [];
    if (!isMemory) {
      const count = Math.max(1, Math.min(8, options.readers ?? 2));
      for (let i = 0; i < count; i++) {
        const reader = new Database(this.#filename, { readonly: true });
        reader.exec("PRAGMA busy_timeout = 5000;");
        reader.exec("PRAGMA temp_store = MEMORY;");
        this.#readers.push(reader);
      }
    }
  }

  #pickReader(): Database {
    if (this.#readers.length === 0) return this.#writer;
    const conn = this.#readers[this.#readerCursor % this.#readers.length]!;
    this.#readerCursor = (this.#readerCursor + 1) % this.#readers.length;
    return conn;
  }

  #enqueueWrite<R>(fn: () => Promise<R> | R): Promise<R> {
    const next = this.#writeQueue.then(() => {
      if (this.#closed) throw new ServerError("unavailable", "database is closed");
      return fn();
    });
    this.#writeQueue = next.catch(() => {});
    return next;
  }

  #makeOps(conn: Database, db: DatabaseDef, writable: boolean): StorageTxOps {
    const pkByTable = new Map<string, string>();
    for (const [name, def] of Object.entries(db.tables)) {
      pkByTable.set(name, primaryKeyOf(name, def).name);
    }
    const assertWritable = () => {
      if (!writable) throw new ServerError("invalid", "cannot mutate database inside a read-only query");
    };
    const tableOf = (tableName: string): { def: TableDef; pk: string } => {
      const def = db.tables[tableName];
      const pk = pkByTable.get(tableName);
      if (!def || !pk) throw new ServerError("invalid", `unknown table '${tableName}'`);
      return { def, pk };
    };

    return {
      async get(tableName, id) {
        const { def, pk } = tableOf(tableName);
        const stmt = conn.query(`SELECT * FROM ${qIdent(tableName)} WHERE ${qIdent(pk)} = ? LIMIT 1`);
        const row = stmt.get(id);
        return row ? decodeRow(def, row) : null;
      },

      async queryIndex(tableName, query: CompiledIndexQuery): Promise<PageResult<Record<string, unknown>>> {
        const { def, pk } = tableOf(tableName);
        const where: string[] = [];
        const params: unknown[] = [];
        for (const cond of query.conditions) {
          const spec = def.columns[cond.field]!;
          where.push(`${qIdent(cond.field)} ${opSql(cond.op)} ?`);
          params.push(encodeCell(spec, cond.value));
        }
        const orderCols = query.fields.includes(pk) ? [...query.fields] : [...query.fields, pk];
        if (query.cursor !== null) {
          const cursorVals = decodeCursor(query.cursor, orderCols.length);
          where.push(cursorTupleCondition(orderCols, cursorVals, query.order, params));
        }
        const dir = query.order === "desc" ? "DESC" : "ASC";
        const whereSql = where.length > 0 ? `WHERE ${where.join(" AND ")}` : "";
        const orderSql = orderCols.map((c) => `${qIdent(c)} ${dir}`).join(", ");
        const sql = `SELECT * FROM ${qIdent(tableName)} ${whereSql} ORDER BY ${orderSql} LIMIT ?`;
        params.push(query.limit + 1);

        const rows = conn.query(sql).all(...params);
        const hasMore = rows.length > query.limit;
        const pageRows = hasMore ? rows.slice(0, query.limit) : rows;
        const items = pageRows.map((r) => decodeRow(def, r));
        let nextCursor: string | null = null;
        if (hasMore && items.length > 0) {
          const last = items[items.length - 1]!;
          nextCursor = encodeCursor(orderCols.map((c) => last[c] ?? null));
        }
        return { items, nextCursor };
      },

      async insert(tableName, row) {
        assertWritable();
        const { def } = tableOf(tableName);
        const cols = Object.keys(def.columns);
        const colList = cols.map(qIdent).join(", ");
        const placeholders = cols.map(() => "?").join(", ");
        const values = cols.map((c) => encodeCell(def.columns[c]!, row[c]));
        try {
          conn.query(`INSERT INTO ${qIdent(tableName)} (${colList}) VALUES (${placeholders})`).run(...values);
        } catch (err) {
          mapSqliteError(err, `insert into '${tableName}'`);
        }
        return row;
      },

      async update(tableName, id, patch) {
        assertWritable();
        const { def, pk } = tableOf(tableName);
        const keys = Object.keys(patch);
        if (keys.length === 0) {
          const existing = await this.get(tableName, id);
          if (!existing) throw new ServerError("not_found", `${tableName} '${String(id)}' not found`);
          return existing;
        }
        const sets = keys.map((k) => `${qIdent(k)} = ?`).join(", ");
        const values = keys.map((k) => encodeCell(def.columns[k]!, patch[k]));
        values.push(id);
        try {
          const res = conn.query(`UPDATE ${qIdent(tableName)} SET ${sets} WHERE ${qIdent(pk)} = ?`).run(...values);
          if (res.changes === 0) {
            throw new ServerError("not_found", `${tableName} '${String(id)}' not found`);
          }
        } catch (err) {
          if (err instanceof ServerError) throw err;
          mapSqliteError(err, `update '${tableName}'`);
        }
        const updated = await this.get(tableName, id);
        if (!updated) throw new ServerError("not_found", `${tableName} '${String(id)}' not found`);
        return updated;
      },

      async upsert(tableName, row) {
        assertWritable();
        const { def, pk } = tableOf(tableName);
        const cols = Object.keys(def.columns);
        const colList = cols.map(qIdent).join(", ");
        const placeholders = cols.map(() => "?").join(", ");
        const updates = cols
          .filter((c) => c !== pk)
          .map((c) => `${qIdent(c)} = excluded.${qIdent(c)}`)
          .join(", ");
        const values = cols.map((c) => encodeCell(def.columns[c]!, row[c]));
        const conflictSql = updates.length > 0 ? `DO UPDATE SET ${updates}` : "DO NOTHING";
        try {
          conn
            .query(`INSERT INTO ${qIdent(tableName)} (${colList}) VALUES (${placeholders}) ON CONFLICT(${qIdent(pk)}) ${conflictSql}`)
            .run(...values);
        } catch (err) {
          mapSqliteError(err, `upsert '${tableName}'`);
        }
        return row;
      },

      async delete(tableName, id) {
        assertWritable();
        const { pk } = tableOf(tableName);
        const res = conn.query(`DELETE FROM ${qIdent(tableName)} WHERE ${qIdent(pk)} = ?`).run(id);
        return res.changes > 0;
      },

      async idempotencyGet(playerId, key) {
        const row = conn
          .query(`SELECT "payload" FROM "_og_idempotency" WHERE "player_id" = ? AND "key" = ? LIMIT 1`)
          .get(playerId, key);
        if (!row) return null;
        const raw = row["payload"];
        return raw instanceof Uint8Array ? new Uint8Array(raw) : null;
      },

      async idempotencySet(playerId, key, payload, expiresAt) {
        assertWritable();
        conn
          .query(`INSERT OR REPLACE INTO "_og_idempotency" ("player_id", "key", "payload", "expires_at") VALUES (?, ?, ?, ?)`)
          .run(playerId, key, payload, Math.floor(expiresAt));
      },
    };
  }

  async initSchema(db: DatabaseDef, options: StorageSchemaOptions = {}): Promise<void> {
    const next = snapshotDatabase(db);
    await this.#enqueueWrite(() => {
      const row = this.#writer.query(`SELECT "snapshot" FROM "_og_schema" WHERE "id" = 1`).get();
      const prev: DatabaseSnapshot | null = row && typeof row["snapshot"] === "string"
        ? (JSON.parse(row["snapshot"]) as DatabaseSnapshot)
        : null;
      const diff = diffSchema(prev, next);
      if (diff.destructive.length > 0 && !options.allowDataLoss) {
        const list = diff.destructive.map((c) => `  - ${describeChange(c)}`).join("\n");
        throw new Error(
          `refusing destructive database schema change without --allow-data-loss:\n${list}`,
        );
      }

      this.#writer.exec("BEGIN IMMEDIATE;");
      try {
        // Apply safe changes first.
        for (const c of diff.safe) {
          if (c.kind === "create_table") {
            this.#writer.exec(createTableSql(c.table));
            for (const idx of c.table.indexes) {
              this.#writer.exec(createIndexSql(c.table.name, idx));
            }
          } else if (c.kind === "add_column") {
            this.#writer.exec(`ALTER TABLE ${qIdent(c.table)} ADD COLUMN ${columnSql(c.column)}`);
          } else if (c.kind === "drop_index") {
            this.#writer.exec(dropIndexSql(c.table, c.index));
          } else if (c.kind === "create_index") {
            this.#writer.exec(createIndexSql(c.table, c.index));
          }
        }

        // Apply destructive changes only when explicitly authorized.
        if (diff.destructive.length > 0 && options.allowDataLoss) {
          const rebuilt = new Set<string>();
          for (const c of diff.destructive) {
            if (c.kind === "drop_table") {
              this.#writer.exec(`DROP TABLE IF EXISTS ${qIdent(c.table)}`);
            } else if ((c.kind === "drop_column" || c.kind === "alter_column") && !rebuilt.has(c.table)) {
              rebuilt.add(c.table);
              const tableSnap = next.tables[c.table];
              if (tableSnap) {
                this.#writer.exec(`DROP TABLE IF EXISTS ${qIdent(tableSnap.name)}`);
                this.#writer.exec(createTableSql(tableSnap));
                for (const idx of tableSnap.indexes) {
                  this.#writer.exec(createIndexSql(tableSnap.name, idx));
                }
              }
            }
          }
        }

        // Ensure all tables/indexes exist even if an empty DB was initialized from scratch.
        for (const t of Object.values(next.tables)) {
          this.#writer.exec(createTableSql(t));
          for (const idx of t.indexes) {
            this.#writer.exec(createIndexSql(t.name, idx));
          }
        }

        this.#writer
          .query(`INSERT OR REPLACE INTO "_og_schema" ("id", "snapshot") VALUES (1, ?)`)
          .run(JSON.stringify(next));
        this.#writer.exec("COMMIT;");
      } catch (e) {
        try {
          this.#writer.exec("ROLLBACK;");
        } catch {
          /* ignore rollback failure */
        }
        throw e;
      }
    });
  }

  async read<R>(db: DatabaseDef, fn: (ops: StorageTxOps) => Promise<R>): Promise<R> {
    if (this.#closed) throw new ServerError("unavailable", "database is closed");
    const conn = this.#pickReader();
    const ops = this.#makeOps(conn, db, false);
    return fn(ops);
  }

  async write<R>(db: DatabaseDef, fn: (ops: StorageTxOps) => Promise<R>): Promise<R> {
    return this.#enqueueWrite(async () => {
      this.#writer.exec("BEGIN IMMEDIATE;");
      try {
        const ops = this.#makeOps(this.#writer, db, true);
        const result = await fn(ops);
        this.#writer.exec("COMMIT;");
        return result;
      } catch (err) {
        try {
          this.#writer.exec("ROLLBACK;");
        } catch {
          /* ignore */
        }
        throw err;
      }
    });
  }

  async acquireLease(name: string, holder: string, ttlMs: number, nowMs: number): Promise<boolean> {
    return this.#enqueueWrite(() => {
      const expiresAt = Math.floor(nowMs + ttlMs);
      this.#writer.exec("BEGIN IMMEDIATE;");
      try {
        const row = this.#writer
          .query(`SELECT "holder", "expires_at" FROM "_og_leases" WHERE "name" = ?`)
          .get(name);
        if (row && Number(row["expires_at"]) > nowMs) {
          this.#writer.exec("COMMIT;");
          return false;
        }
        this.#writer
          .query(`INSERT OR REPLACE INTO "_og_leases" ("name", "holder", "expires_at") VALUES (?, ?, ?)`)
          .run(name, holder, expiresAt);
        this.#writer.exec("COMMIT;");
        return true;
      } catch (e) {
        try {
          this.#writer.exec("ROLLBACK;");
        } catch {
          /* ignore */
        }
        throw e;
      }
    });
  }

  async pruneIdempotency(nowMs: number): Promise<void> {
    await this.#enqueueWrite(() => {
      this.#writer.query(`DELETE FROM "_og_idempotency" WHERE "expires_at" <= ?`).run(Math.floor(nowMs));
    });
  }

  async close(): Promise<void> {
    await this.#enqueueWrite(() => {
      if (this.#closed) return;
      this.#closed = true;
      for (const r of this.#readers) {
        try {
          r.close();
        } catch {
          /* ignore */
        }
      }
      this.#readers.length = 0;
      this.#writer.close();
    });
  }
}
