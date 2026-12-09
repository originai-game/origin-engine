// Engine database client types, forced-index range builder, row validation,
// keyset cursor encoding, and StorageDriver abstraction shared by SQLite and Postgres.

import type {
  AnyColumnSpec,
  ColumnsDef,
  DatabaseDef,
  IndexDef,
  PrimaryKeyType,
  TableDef,
  TableInsert,
  TablePatch,
  DbRow,
} from "../../server-schema.ts";
import { ServerError } from "../error.ts";
import { validateValue } from "../validate.ts";
import { generateId } from "./uuidv7.ts";

export const MAX_QUERY_LIMIT = 1000;

export type SortOrder = "asc" | "desc";

export interface PageResult<Row> {
  readonly items: readonly Row[];
  readonly nextCursor: string | null;
}

export type IndexConditionOp = "eq" | "gt" | "gte" | "lt" | "lte";

export interface IndexCondition {
  readonly field: string;
  readonly op: IndexConditionOp;
  readonly value: string | number | boolean;
}

export interface CompiledIndexQuery {
  readonly indexName: string;
  readonly fields: readonly string[];
  readonly conditions: readonly IndexCondition[];
  readonly order: SortOrder;
  readonly limit: number;
  readonly cursor: string | null;
}

type IndexNamesOf<T extends TableDef> = T["indexes"][number]["name"];

type IndexByName<T extends TableDef, Name extends string> = Extract<T["indexes"][number], IndexDef<Name, readonly string[]>>;

type ColScalar<C extends ColumnsDef, F extends string> = F extends keyof C
  ? C[F] extends { readonly __ogType?: infer V }
    ? V
    : never
  : never;

/**
 * Compile-time prefix-enforcing range builder for an index's fields tuple `Fields`.
 * Call `.eq(firstField, val)` in order, optionally ending with `.gt/.gte/.lt/.lte` on the current field.
 */
export interface IndexRangeBuilder<C extends ColumnsDef, Fields extends readonly string[]> {
  eq<V extends Fields extends readonly [infer Head extends string, ...string[]] ? ColScalar<C, Head> : never>(
    field: Fields extends readonly [infer Head extends string, ...string[]] ? Head : never,
    value: V,
  ): Fields extends readonly [string, ...infer Tail extends readonly string[]]
    ? IndexRangeBuilder<C, Tail>
    : IndexRangeTerminal;
  gt<V extends Fields extends readonly [infer Head extends string, ...string[]] ? ColScalar<C, Head> : never>(
    field: Fields extends readonly [infer Head extends string, ...string[]] ? Head : never,
    value: V,
  ): IndexRangeBounds<C, Fields extends readonly [infer Head extends string, ...string[]] ? Head : never>;
  gte<V extends Fields extends readonly [infer Head extends string, ...string[]] ? ColScalar<C, Head> : never>(
    field: Fields extends readonly [infer Head extends string, ...string[]] ? Head : never,
    value: V,
  ): IndexRangeBounds<C, Fields extends readonly [infer Head extends string, ...string[]] ? Head : never>;
  lt<V extends Fields extends readonly [infer Head extends string, ...string[]] ? ColScalar<C, Head> : never>(
    field: Fields extends readonly [infer Head extends string, ...string[]] ? Head : never,
    value: V,
  ): IndexRangeBounds<C, Fields extends readonly [infer Head extends string, ...string[]] ? Head : never>;
  lte<V extends Fields extends readonly [infer Head extends string, ...string[]] ? ColScalar<C, Head> : never>(
    field: Fields extends readonly [infer Head extends string, ...string[]] ? Head : never,
    value: V,
  ): IndexRangeBounds<C, Fields extends readonly [infer Head extends string, ...string[]] ? Head : never>;
}

export interface IndexRangeBounds<C extends ColumnsDef, Head extends string> {
  gt(field: Head, value: ColScalar<C, Head>): IndexRangeTerminal;
  gte(field: Head, value: ColScalar<C, Head>): IndexRangeTerminal;
  lt(field: Head, value: ColScalar<C, Head>): IndexRangeTerminal;
  lte(field: Head, value: ColScalar<C, Head>): IndexRangeTerminal;
}

export interface IndexRangeTerminal {}

export interface IndexQuery<Row> {
  order(direction: SortOrder): IndexQuery<Row>;
  take(limit: number): Promise<readonly Row[]>;
  first(): Promise<Row | null>;
  paginate(options: { readonly limit: number; readonly cursor?: string | null }): Promise<PageResult<Row>>;
}

export interface ReadTableClient<T extends TableDef> {
  get(id: PrimaryKeyType<T>): Promise<DbRow<T> | null>;
  withIndex<Name extends IndexNamesOf<T> & string>(
    indexName: Name,
    range?: (q: IndexRangeBuilder<T["columns"], IndexByName<T, Name>["fields"]>) => unknown,
  ): IndexQuery<DbRow<T>>;
}

export interface WriteTableClient<T extends TableDef> extends ReadTableClient<T> {
  insert(row: TableInsert<T>): Promise<DbRow<T>>;
  update(id: PrimaryKeyType<T>, patch: TablePatch<T>): Promise<DbRow<T>>;
  upsert(row: TableInsert<T>): Promise<DbRow<T>>;
  delete(id: PrimaryKeyType<T>): Promise<boolean>;
}

export type ReadDatabaseClient<D extends DatabaseDef> = {
  readonly [K in keyof D["tables"]]: ReadTableClient<D["tables"][K]>;
};

export type WriteDatabaseClient<D extends DatabaseDef> = {
  readonly [K in keyof D["tables"]]: WriteTableClient<D["tables"][K]>;
};

// ── Runtime index range builder ──────────────────────────────────────────

export function buildIndexConditions(tableName: string, indexDef: IndexDef, build?: (q: unknown) => unknown): IndexCondition[] {
  const conditions: IndexCondition[] = [];
  if (!build) return conditions;
  let pos = 0;
  let rangedField: string | null = null;
  let hasLower = false;
  let hasUpper = false;

  const expectField = (field: string, op: IndexConditionOp) => {
    if (rangedField !== null) {
      if (field !== rangedField) {
        throw new ServerError("invalid", `index '${tableName}.${indexDef.name}': cannot constrain '${field}' after range on '${rangedField}'`);
      }
      if (op === "eq") {
        throw new ServerError("invalid", `index '${tableName}.${indexDef.name}': cannot use eq after range on '${field}'`);
      }
    } else {
      const expected = indexDef.fields[pos];
      if (expected !== field) {
        throw new ServerError(
          "invalid",
          `index '${tableName}.${indexDef.name}': expected prefix field '${expected ?? "<end>"}', got '${field}'`,
        );
      }
    }
    if (op === "gt" || op === "gte") {
      if (hasLower) throw new ServerError("invalid", `index '${tableName}.${indexDef.name}': duplicate lower bound on '${field}'`);
      hasLower = true;
      rangedField = field;
    } else if (op === "lt" || op === "lte") {
      if (hasUpper) throw new ServerError("invalid", `index '${tableName}.${indexDef.name}': duplicate upper bound on '${field}'`);
      hasUpper = true;
      rangedField = field;
    } else {
      pos++;
    }
  };

  const api = {
    eq(field: string, value: string | number | boolean) {
      expectField(field, "eq");
      conditions.push({ field, op: "eq", value });
      return api;
    },
    gt(field: string, value: string | number | boolean) {
      expectField(field, "gt");
      conditions.push({ field, op: "gt", value });
      return api;
    },
    gte(field: string, value: string | number | boolean) {
      expectField(field, "gte");
      conditions.push({ field, op: "gte", value });
      return api;
    },
    lt(field: string, value: string | number | boolean) {
      expectField(field, "lt");
      conditions.push({ field, op: "lt", value });
      return api;
    },
    lte(field: string, value: string | number | boolean) {
      expectField(field, "lte");
      conditions.push({ field, op: "lte", value });
      return api;
    },
  };
  build(api);
  return conditions;
}

export function clampLimit(limit: number): number {
  if (!Number.isInteger(limit) || limit < 1 || limit > MAX_QUERY_LIMIT) {
    throw new ServerError("invalid", `query limit must be an integer between 1 and ${MAX_QUERY_LIMIT}`);
  }
  return limit;
}

// ── Keyset cursor codec (base64url JSON tuple) ───────────────────────────

const utf8Encoder = new TextEncoder();
const utf8Decoder = new TextDecoder("utf-8", { fatal: true });

export function toBase64Url(bytes: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]!);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function fromBase64Url(text: string): Uint8Array {
  const padded = text.replace(/-/g, "+").replace(/_/g, "/") + "=".repeat((4 - (text.length % 4)) % 4);
  const bin = atob(padded);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function encodeCursor(values: readonly unknown[]): string {
  return toBase64Url(utf8Encoder.encode(JSON.stringify(values)));
}

export function decodeCursor(cursor: string, expectedLength: number): readonly (string | number | boolean | null)[] {
  try {
    const parsed = JSON.parse(utf8Decoder.decode(fromBase64Url(cursor))) as unknown;
    if (!Array.isArray(parsed) || parsed.length !== expectedLength) {
      throw new Error("length mismatch");
    }
    for (const v of parsed) {
      if (v !== null && typeof v !== "string" && typeof v !== "number" && typeof v !== "boolean") {
        throw new Error("invalid scalar");
      }
    }
    return parsed as (string | number | boolean | null)[];
  } catch {
    throw new ServerError("invalid", "invalid pagination cursor");
  }
}

// ── Row & column validation/normalization ────────────────────────────────

const I32_MIN = -2147483648;
const I32_MAX = 2147483647;
const U32_MAX = 4294967295;

export function validateColumnValue(tableName: string, colName: string, spec: AnyColumnSpec, value: unknown): unknown {
  const path = `${tableName}.${colName}`;
  if (value === null || value === undefined) {
    if (spec.optional) return null;
    throw new ServerError("invalid", `${path}: required column cannot be null`);
  }
  switch (spec.$ogColumn) {
    case "id":
    case "str": {
      if (typeof value !== "string") throw new ServerError("invalid", `${path}: expected string`);
      if (spec.min !== undefined && value.length < spec.min) throw new ServerError("invalid", `${path}: length must be >= ${spec.min}`);
      if (spec.max !== undefined && value.length > spec.max) throw new ServerError("invalid", `${path}: length exceeds ${spec.max}`);
      return value;
    }
    case "bool":
      if (typeof value !== "boolean") throw new ServerError("invalid", `${path}: expected boolean`);
      return value;
    case "i32":
      if (typeof value !== "number" || !Number.isInteger(value) || value < I32_MIN || value > I32_MAX) {
        throw new ServerError("invalid", `${path}: expected i32`);
      }
      if (spec.min !== undefined && value < spec.min) throw new ServerError("invalid", `${path}: must be >= ${spec.min}`);
      if (spec.max !== undefined && value > spec.max) throw new ServerError("invalid", `${path}: must be <= ${spec.max}`);
      return value;
    case "u32":
      if (typeof value !== "number" || !Number.isInteger(value) || value < 0 || value > U32_MAX) {
        throw new ServerError("invalid", `${path}: expected u32`);
      }
      if (spec.min !== undefined && value < spec.min) throw new ServerError("invalid", `${path}: must be >= ${spec.min}`);
      if (spec.max !== undefined && value > spec.max) throw new ServerError("invalid", `${path}: must be <= ${spec.max}`);
      return value;
    case "int":
      if (typeof value !== "number" || !Number.isSafeInteger(value)) {
        throw new ServerError("invalid", `${path}: expected safe integer`);
      }
      if (spec.min !== undefined && value < spec.min) throw new ServerError("invalid", `${path}: must be >= ${spec.min}`);
      if (spec.max !== undefined && value > spec.max) throw new ServerError("invalid", `${path}: must be <= ${spec.max}`);
      return value;
    case "f64":
      if (typeof value !== "number" || !Number.isFinite(value)) {
        throw new ServerError("invalid", `${path}: expected finite number`);
      }
      if (spec.min !== undefined && value < spec.min) throw new ServerError("invalid", `${path}: must be >= ${spec.min}`);
      if (spec.max !== undefined && value > spec.max) throw new ServerError("invalid", `${path}: must be <= ${spec.max}`);
      return value;
    case "bytes":
      if (!(value instanceof Uint8Array)) throw new ServerError("invalid", `${path}: expected Uint8Array`);
      if (spec.max !== undefined && value.byteLength > spec.max) throw new ServerError("invalid", `${path}: byte length exceeds ${spec.max}`);
      return new Uint8Array(value);
    case "json":
      if (!spec.schema) throw new ServerError("failed", `${path}: missing json column schema`);
      return validateValue(spec.schema, value, path);
  }
}

export function prepareInsertRow(tableName: string, def: TableDef, input: Record<string, unknown>, nowMs: number): Record<string, unknown> {
  const allowed = new Set(Object.keys(def.columns));
  for (const k of Object.keys(input)) {
    if (!allowed.has(k)) throw new ServerError("invalid", `${tableName}.${k}: unknown column`);
  }
  const out: Record<string, unknown> = {};
  for (const [colName, spec] of Object.entries(def.columns)) {
    let v = input[colName];
    if (v === undefined) {
      if (spec.$ogColumn === "id") {
        v = generateId(nowMs);
      } else if (spec.hasDefault) {
        v = structuredClone(spec.default);
      } else if (spec.optional) {
        v = null;
      } else {
        throw new ServerError("invalid", `${tableName}.${colName}: missing required column`);
      }
    }
    out[colName] = validateColumnValue(tableName, colName, spec, v);
  }
  return out;
}

export function preparePatchRow(tableName: string, def: TableDef, pkName: string, patch: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const [colName, v] of Object.entries(patch)) {
    if (v === undefined) continue;
    if (colName === pkName) {
      throw new ServerError("invalid", `${tableName}.${colName}: primary key cannot be modified in update()`);
    }
    const spec = def.columns[colName];
    if (!spec) throw new ServerError("invalid", `${tableName}.${colName}: unknown column`);
    out[colName] = validateColumnValue(tableName, colName, spec, v);
  }
  return out;
}

// ── Storage driver contract (SQLite / Postgres) ──────────────────────────

export interface StorageSchemaOptions {
  readonly allowDataLoss?: boolean;
}

export interface StorageTxOps {
  get(tableName: string, id: string | number): Promise<Record<string, unknown> | null>;
  queryIndex(tableName: string, query: CompiledIndexQuery): Promise<PageResult<Record<string, unknown>>>;
  insert(tableName: string, row: Record<string, unknown>): Promise<Record<string, unknown>>;
  update(tableName: string, id: string | number, patch: Record<string, unknown>): Promise<Record<string, unknown>>;
  upsert(tableName: string, row: Record<string, unknown>): Promise<Record<string, unknown>>;
  delete(tableName: string, id: string | number): Promise<boolean>;
  idempotencyGet(playerId: string, key: string, nowMs?: number): Promise<Uint8Array | null>;
  idempotencySet(playerId: string, key: string, payload: Uint8Array, expiresAt: number): Promise<void>;
}

export interface StorageDriver {
  readonly kind: "sqlite" | "postgres";
  initSchema(db: DatabaseDef, options?: StorageSchemaOptions): Promise<void>;
  read<R>(db: DatabaseDef, fn: (ops: StorageTxOps) => Promise<R>): Promise<R>;
  write<R>(db: DatabaseDef, fn: (ops: StorageTxOps) => Promise<R>): Promise<R>;
  acquireLease(name: string, holder: string, ttlMs: number, nowMs: number): Promise<boolean>;
  pruneIdempotency(nowMs: number): Promise<void>;
  close(): Promise<void>;
}

/** Wraps StorageTxOps into the user-facing strongly-typed `ctx.db` object. */
export function createDbProxy<D extends DatabaseDef>(
  db: D,
  ops: StorageTxOps,
  writable: boolean,
  nowMs: () => number,
): WriteDatabaseClient<D> {
  const client: Record<string, unknown> = {};
  for (const [tableName, tableDef] of Object.entries(db.tables)) {
    const pkEntry = Object.entries(tableDef.columns).find(([, c]) => c.primaryKey)!;
    const pkName = pkEntry[0];
    const pkSpec = pkEntry[1];
    const indexMap = new Map<string, IndexDef>(tableDef.indexes.map((i) => [i.name, i]));

    const readTable = {
      async get(id: string | number) {
        const cleanId = validateColumnValue(tableName, pkName, pkSpec, id) as string | number;
        return ops.get(tableName, cleanId);
      },
      withIndex(indexName: string, range?: (q: unknown) => unknown) {
        const indexDef = indexMap.get(indexName);
        if (!indexDef) {
          throw new ServerError("invalid", `table '${tableName}' has no index named '${indexName}'`);
        }
        const conditions = buildIndexConditions(tableName, indexDef, range);
        for (const c of conditions) {
          const spec = tableDef.columns[c.field]!;
          validateColumnValue(tableName, c.field, spec, c.value);
        }
        let direction: SortOrder = "asc";
        const queryObj: IndexQuery<Record<string, unknown>> = {
          order(dir) {
            direction = dir;
            return queryObj;
          },
          async take(limit) {
            const page = await ops.queryIndex(tableName, {
              indexName,
              fields: indexDef.fields,
              conditions,
              order: direction,
              limit: clampLimit(limit),
              cursor: null,
            });
            return page.items;
          },
          async first() {
            const page = await ops.queryIndex(tableName, {
              indexName,
              fields: indexDef.fields,
              conditions,
              order: direction,
              limit: 1,
              cursor: null,
            });
            return page.items[0] ?? null;
          },
          async paginate(options) {
            return ops.queryIndex(tableName, {
              indexName,
              fields: indexDef.fields,
              conditions,
              order: direction,
              limit: clampLimit(options.limit),
              cursor: options.cursor ?? null,
            });
          },
        };
        return queryObj;
      },
    };

    if (!writable) {
      client[tableName] = readTable;
    } else {
      client[tableName] = {
        ...readTable,
        async insert(row: Record<string, unknown>) {
          const clean = prepareInsertRow(tableName, tableDef, row, nowMs());
          return ops.insert(tableName, clean);
        },
        async update(id: string | number, patch: Record<string, unknown>) {
          const cleanId = validateColumnValue(tableName, pkName, pkSpec, id) as string | number;
          const cleanPatch = preparePatchRow(tableName, tableDef, pkName, patch);
          return ops.update(tableName, cleanId, cleanPatch);
        },
        async upsert(row: Record<string, unknown>) {
          const clean = prepareInsertRow(tableName, tableDef, row, nowMs());
          return ops.upsert(tableName, clean);
        },
        async delete(id: string | number) {
          const cleanId = validateColumnValue(tableName, pkName, pkSpec, id) as string | number;
          return ops.delete(tableName, cleanId);
        },
      };
    }
  }
  return client as WriteDatabaseClient<D>;
}
