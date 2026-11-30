// Engine built-in PostgreSQL storage driver over Bun's native `Bun.sql`:
// - Zero external dependencies; selected via `--database-url` / `OG_DATABASE_URL`.
// - Parameterized $1..$N queries with forced index prefix predicates and keyset pagination.
// - SERIALIZABLE write transactions with automatic retry on SQLSTATE 40001.
// - Identical `_og_schema`, `_og_idempotency`, `_og_leases` contract as SqliteStorageDriver.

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

interface BunSqlClient {
  unsafe(query: string, params?: unknown[]): Promise<Record<string, unknown>[] & { count?: number }>;
  begin<R>(options: string, fn: (tx: BunSqlClient) => Promise<R>): Promise<R>;
  begin<R>(fn: (tx: BunSqlClient) => Promise<R>): Promise<R>;
  close(): Promise<void>;
}

type BunSqlCtor = new (url: string) => BunSqlClient;

function openBunSql(url: string): BunSqlClient {
  const b = (globalThis as unknown as { Bun?: { SQL?: BunSqlCtor } }).Bun;
  if (!b?.SQL) {
    throw new Error("Postgres driver requires Bun's built-in Bun.SQL runtime (Bun >= 1.2)");
  }
  return new b.SQL(url);
}

function qIdent(name: string): string {
  return `"${name.replace(/"/g, '""')}"`;
}

function pgType(kind: ColumnKind): string {
  switch (kind) {
    case "id":
    case "str":
      return "TEXT";
    case "bool":
      return "BOOLEAN";
    case "i32":
      return "INTEGER";
    case "u32":
    case "int":
      return "BIGINT";
    case "f64":
      return "DOUBLE PRECISION";
    case "bytes":
      return "BYTEA";
    case "json":
      return "JSONB";
  }
}

function pgDefaultLiteral(col: ColumnSnapshot): string {
  if (!col.hasDefault) return "";
  const v = col.default;
  if (v === null || v === undefined) return " DEFAULT NULL";
  if (col.kind === "json") {
    return ` DEFAULT '${JSON.stringify(v).replace(/'/g, "''")}'::jsonb`;
  }
  if (typeof v === "boolean") return ` DEFAULT ${v ? "TRUE" : "FALSE"}`;
  if (typeof v === "number") return ` DEFAULT ${v}`;
  if (typeof v === "string") return ` DEFAULT '${v.replace(/'/g, "''")}'`;
  return "";
}

function columnSql(col: ColumnSnapshot): string {
  const parts = [qIdent(col.name), pgType(col.kind)];
  if (col.primaryKey) parts.push("PRIMARY KEY");
  else if (!col.optional) parts.push("NOT NULL");
  const def = pgDefaultLiteral(col);
  if (def) parts.push(def.trim());
  return parts.join(" ");
}

function createTableSql(table: TableSnapshot): string {
  return `CREATE TABLE IF NOT EXISTS ${qIdent(table.name)} (${table.columns.map(columnSql).join(", ")})`;
}

function createIndexSql(tableName: string, idx: IndexSnapshot): string {
  const unique = idx.unique ? "UNIQUE " : "";
  return `CREATE ${unique}INDEX IF NOT EXISTS ${qIdent(`idx_${tableName}_${idx.name}`)} ON ${qIdent(tableName)} (${idx.fields.map(qIdent).join(", ")})`;
}

function dropIndexSql(tableName: string, idxName: string): string {
  return `DROP INDEX IF EXISTS ${qIdent(`idx_${tableName}_${idxName}`)}`;
}

function encodeCell(spec: AnyColumnSpec, value: unknown): unknown {
  if (value === null || value === undefined) return null;
  if (spec.$ogColumn === "json") return JSON.stringify(value);
  return value;
}

function decodeCell(spec: AnyColumnSpec, raw: unknown): unknown {
  if (raw === null || raw === undefined) return null;
  switch (spec.$ogColumn) {
    case "bool":
      return Boolean(raw);
    case "u32":
    case "int":
    case "i32":
    case "f64":
      return typeof raw === "bigint" ? Number(raw) : typeof raw === "string" ? Number(raw) : raw;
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

function opSql(op: "eq" | "gt" | "gte" | "lt" | "lte"): string {
  switch (op) {
    case "eq": return "=";
    case "gt": return ">";
    case "gte": return ">=";
    case "lt": return "<";
    case "lte": return "<=";
  }
}

function pgErrorCode(err: unknown): string {
  if (typeof err === "object" && err !== null) {
    const code = (err as { code?: unknown; errno?: unknown }).code ?? (err as { errno?: unknown }).errno;
    if (typeof code === "string") return code;
  }
  return "";
}

function mapPgError(err: unknown, context: string): never {
  const code = pgErrorCode(err);
  const msg = err instanceof Error ? err.message : String(err);
  if (code === "23505" || msg.includes("duplicate key value")) {
    throw new ServerError("conflict", `${context}: ${msg}`);
  }
  throw new ServerError("failed", `${context}: ${msg}`);
}

export class PostgresStorageDriver implements StorageDriver {
  readonly kind = "postgres" as const;
  readonly #sql: BunSqlClient;

  constructor(url: string) {
    this.#sql = openBunSql(url);
  }

  #makeOps(tx: BunSqlClient, db: DatabaseDef, writable: boolean): StorageTxOps {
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
        const rows = await tx.unsafe(`SELECT * FROM ${qIdent(tableName)} WHERE ${qIdent(pk)} = $1 LIMIT 1`, [id]);
        return rows[0] ? decodeRow(def, rows[0]) : null;
      },

      async queryIndex(tableName, query: CompiledIndexQuery): Promise<PageResult<Record<string, unknown>>> {
        const { def, pk } = tableOf(tableName);
        const where: string[] = [];
        const params: unknown[] = [];
        const addParam = (v: unknown) => {
          params.push(v);
          return `$${params.length}`;
        };
        for (const cond of query.conditions) {
          const spec = def.columns[cond.field]!;
          where.push(`${qIdent(cond.field)} ${opSql(cond.op)} ${addParam(encodeCell(spec, cond.value))}`);
        }
        const orderCols = query.fields.includes(pk) ? [...query.fields] : [...query.fields, pk];
        if (query.cursor !== null) {
          const cursorVals = decodeCursor(query.cursor, orderCols.length);
          const cmp = query.order === "asc" ? ">" : "<";
          if (cursorVals.every((v) => v !== null)) {
            const lhs = `(${orderCols.map(qIdent).join(", ")})`;
            const rhs = `(${cursorVals.map((v) => addParam(v)).join(", ")})`;
            where.push(`${lhs} ${cmp} ${rhs}`);
          } else {
            const branches: string[] = [];
            for (let i = 0; i < orderCols.length; i++) {
              const parts: string[] = [];
              for (let j = 0; j < i; j++) {
                const vj = cursorVals[j]!;
                if (vj === null) parts.push(`${qIdent(orderCols[j]!)} IS NULL`);
                else parts.push(`${qIdent(orderCols[j]!)} = ${addParam(vj)}`);
              }
              const vi = cursorVals[i]!;
              if (vi === null) {
                if (query.order === "desc") parts.push(`${qIdent(orderCols[i]!)} IS NOT NULL`);
                else continue;
              } else {
                parts.push(`${qIdent(orderCols[i]!)} ${cmp} ${addParam(vi)}`);
              }
              branches.push(`(${parts.join(" AND ")})`);
            }
            where.push(branches.length > 0 ? `(${branches.join(" OR ")})` : "FALSE");
          }
        }
        const dir = query.order === "desc" ? "DESC" : "ASC";
        const whereSql = where.length > 0 ? `WHERE ${where.join(" AND ")}` : "";
        const orderSql = orderCols.map((c) => `${qIdent(c)} ${dir}`).join(", ");
        const limitParam = addParam(query.limit + 1);
        const rows = await tx.unsafe(
          `SELECT * FROM ${qIdent(tableName)} ${whereSql} ORDER BY ${orderSql} LIMIT ${limitParam}`,
          params,
        );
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
        const placeholders = cols.map((c, i) => (def.columns[c]!.$ogColumn === "json" ? `$${i + 1}::jsonb` : `$${i + 1}`)).join(", ");
        const values = cols.map((c) => encodeCell(def.columns[c]!, row[c]));
        try {
          await tx.unsafe(`INSERT INTO ${qIdent(tableName)} (${colList}) VALUES (${placeholders})`, values);
        } catch (err) {
          mapPgError(err, `insert into '${tableName}'`);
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
        const sets = keys
          .map((k, i) => `${qIdent(k)} = $${i + 1}${def.columns[k]!.$ogColumn === "json" ? "::jsonb" : ""}`)
          .join(", ");
        const values = keys.map((k) => encodeCell(def.columns[k]!, patch[k]));
        values.push(id);
        try {
          const rows = await tx.unsafe(
            `UPDATE ${qIdent(tableName)} SET ${sets} WHERE ${qIdent(pk)} = $${values.length} RETURNING *`,
            values,
          );
          if (rows.length === 0) throw new ServerError("not_found", `${tableName} '${String(id)}' not found`);
          return decodeRow(def, rows[0]!);
        } catch (err) {
          if (err instanceof ServerError) throw err;
          mapPgError(err, `update '${tableName}'`);
        }
      },

      async upsert(tableName, row) {
        assertWritable();
        const { def, pk } = tableOf(tableName);
        const cols = Object.keys(def.columns);
        const colList = cols.map(qIdent).join(", ");
        const placeholders = cols.map((c, i) => (def.columns[c]!.$ogColumn === "json" ? `$${i + 1}::jsonb` : `$${i + 1}`)).join(", ");
        const updates = cols
          .filter((c) => c !== pk)
          .map((c) => `${qIdent(c)} = EXCLUDED.${qIdent(c)}`)
          .join(", ");
        const values = cols.map((c) => encodeCell(def.columns[c]!, row[c]));
        const conflictSql = updates.length > 0 ? `DO UPDATE SET ${updates}` : "DO NOTHING";
        try {
          await tx.unsafe(
            `INSERT INTO ${qIdent(tableName)} (${colList}) VALUES (${placeholders}) ON CONFLICT (${qIdent(pk)}) ${conflictSql}`,
            values,
          );
        } catch (err) {
          mapPgError(err, `upsert '${tableName}'`);
        }
        return row;
      },

      async delete(tableName, id) {
        assertWritable();
        const { pk } = tableOf(tableName);
        const rows = await tx.unsafe(`DELETE FROM ${qIdent(tableName)} WHERE ${qIdent(pk)} = $1 RETURNING ${qIdent(pk)}`, [id]);
        return rows.length > 0;
      },

      async idempotencyGet(playerId, key) {
        const rows = await tx.unsafe(
          `SELECT "payload" FROM "_og_idempotency" WHERE "player_id" = $1 AND "key" = $2 LIMIT 1`,
          [playerId, key],
        );
        const raw = rows[0]?.["payload"];
        return raw instanceof Uint8Array ? new Uint8Array(raw) : null;
      },

      async idempotencySet(playerId, key, payload, expiresAt) {
        assertWritable();
        await tx.unsafe(
          `INSERT INTO "_og_idempotency" ("player_id", "key", "payload", "expires_at") VALUES ($1, $2, $3, $4)
           ON CONFLICT ("player_id", "key") DO UPDATE SET "payload" = EXCLUDED."payload", "expires_at" = EXCLUDED."expires_at"`,
          [playerId, key, payload, Math.floor(expiresAt)],
        );
      },
    };
  }

  async initSchema(db: DatabaseDef, options: StorageSchemaOptions = {}): Promise<void> {
    const next = snapshotDatabase(db);
    await this.#sql.begin(async (tx) => {
      await tx.unsafe(`
        CREATE TABLE IF NOT EXISTS "_og_schema" (
          "id" INTEGER PRIMARY KEY CHECK ("id" = 1),
          "snapshot" TEXT NOT NULL
        );
      `);
      await tx.unsafe(`
        CREATE TABLE IF NOT EXISTS "_og_idempotency" (
          "player_id" TEXT NOT NULL,
          "key" TEXT NOT NULL,
          "payload" BYTEA NOT NULL,
          "expires_at" BIGINT NOT NULL,
          PRIMARY KEY ("player_id", "key")
        );
      `);
      await tx.unsafe(`CREATE INDEX IF NOT EXISTS "idx_og_idempotency_exp" ON "_og_idempotency" ("expires_at");`);
      await tx.unsafe(`
        CREATE TABLE IF NOT EXISTS "_og_leases" (
          "name" TEXT PRIMARY KEY,
          "holder" TEXT NOT NULL,
          "expires_at" BIGINT NOT NULL
        );
      `);

      const rows = await tx.unsafe(`SELECT "snapshot" FROM "_og_schema" WHERE "id" = 1`);
      const prev: DatabaseSnapshot | null = rows[0] && typeof rows[0]["snapshot"] === "string"
        ? (JSON.parse(rows[0]["snapshot"]) as DatabaseSnapshot)
        : null;
      const diff = diffSchema(prev, next);
      if (diff.destructive.length > 0 && !options.allowDataLoss) {
        const list = diff.destructive.map((c) => `  - ${describeChange(c)}`).join("\n");
        throw new Error(`refusing destructive database schema change without --allow-data-loss:\n${list}`);
      }

      for (const c of diff.safe) {
        if (c.kind === "create_table") {
          await tx.unsafe(createTableSql(c.table));
          for (const idx of c.table.indexes) await tx.unsafe(createIndexSql(c.table.name, idx));
        } else if (c.kind === "add_column") {
          await tx.unsafe(`ALTER TABLE ${qIdent(c.table)} ADD COLUMN ${columnSql(c.column)}`);
        } else if (c.kind === "drop_index") {
          await tx.unsafe(dropIndexSql(c.table, c.index));
        } else if (c.kind === "create_index") {
          await tx.unsafe(createIndexSql(c.table, c.index));
        }
      }

      if (diff.destructive.length > 0 && options.allowDataLoss) {
        const rebuilt = new Set<string>();
        for (const c of diff.destructive) {
          if (c.kind === "drop_table") {
            await tx.unsafe(`DROP TABLE IF EXISTS ${qIdent(c.table)}`);
          } else if ((c.kind === "drop_column" || c.kind === "alter_column") && !rebuilt.has(c.table)) {
            rebuilt.add(c.table);
            const tableSnap = next.tables[c.table];
            if (tableSnap) {
              await tx.unsafe(`DROP TABLE IF EXISTS ${qIdent(tableSnap.name)}`);
              await tx.unsafe(createTableSql(tableSnap));
              for (const idx of tableSnap.indexes) await tx.unsafe(createIndexSql(tableSnap.name, idx));
            }
          }
        }
      }

      for (const t of Object.values(next.tables)) {
        await tx.unsafe(createTableSql(t));
        for (const idx of t.indexes) await tx.unsafe(createIndexSql(t.name, idx));
      }

      await tx.unsafe(
        `INSERT INTO "_og_schema" ("id", "snapshot") VALUES (1, $1) ON CONFLICT ("id") DO UPDATE SET "snapshot" = EXCLUDED."snapshot"`,
        [JSON.stringify(next)],
      );
    });
  }

  async read<R>(db: DatabaseDef, fn: (ops: StorageTxOps) => Promise<R>): Promise<R> {
    return this.#sql.begin("READ ONLY", async (tx) => fn(this.#makeOps(tx, db, false)));
  }

  async write<R>(db: DatabaseDef, fn: (ops: StorageTxOps) => Promise<R>): Promise<R> {
    const maxAttempts = 3;
    for (let attempt = 1; attempt <= maxAttempts; attempt++) {
      try {
        return await this.#sql.begin("ISOLATION LEVEL SERIALIZABLE", async (tx) =>
          fn(this.#makeOps(tx, db, true)),
        );
      } catch (err) {
        if (pgErrorCode(err) === "40001" && attempt < maxAttempts) {
          continue;
        }
        throw err;
      }
    }
    throw new ServerError("conflict", "database transaction serialization conflict");
  }

  async acquireLease(name: string, holder: string, ttlMs: number, nowMs: number): Promise<boolean> {
    const expiresAt = Math.floor(nowMs + ttlMs);
    const rows = await this.#sql.unsafe(
      `INSERT INTO "_og_leases" ("name", "holder", "expires_at") VALUES ($1, $2, $3)
       ON CONFLICT ("name") DO UPDATE SET "holder" = EXCLUDED."holder", "expires_at" = EXCLUDED."expires_at"
       WHERE "_og_leases"."expires_at" <= $4
       RETURNING "name"`,
      [name, holder, expiresAt, Math.floor(nowMs)],
    );
    return rows.length > 0;
  }

  async pruneIdempotency(nowMs: number): Promise<void> {
    await this.#sql.unsafe(`DELETE FROM "_og_idempotency" WHERE "expires_at" <= $1`, [Math.floor(nowMs)]);
  }

  async close(): Promise<void> {
    await this.#sql.close();
  }
}
