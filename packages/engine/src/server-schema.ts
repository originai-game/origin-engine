// Pure server contract and database schema factories, shared by game code,
// `server/` code, and `og-cook`'s closed schema evaluator (no host I/O).

export interface SchemaNode<T = unknown> {
  readonly $ogSchema: string;
  readonly __ogType?: T;
}

export interface BoolSchema extends SchemaNode<boolean> {
  readonly $ogSchema: "bool";
}

export interface IntRangeOptions {
  readonly min?: number;
  readonly max?: number;
}

export interface I32Schema extends SchemaNode<number> {
  readonly $ogSchema: "i32";
  readonly min?: number;
  readonly max?: number;
}

export interface U32Schema extends SchemaNode<number> {
  readonly $ogSchema: "u32";
  readonly min?: number;
  readonly max?: number;
}

/** Exact safe integer (`[-2^53+1, 2^53-1]`), stored as 64-bit INTEGER/BIGINT in DB. */
export interface IntSchema extends SchemaNode<number> {
  readonly $ogSchema: "int";
  readonly min?: number;
  readonly max?: number;
}

export interface F64Schema extends SchemaNode<number> {
  readonly $ogSchema: "f64";
  readonly min?: number;
  readonly max?: number;
}

export interface StrOptions {
  readonly min?: number;
  readonly max?: number;
  readonly pattern?: string;
}

export interface StrSchema extends SchemaNode<string> {
  readonly $ogSchema: "str";
  readonly min?: number;
  readonly max: number;
  readonly pattern?: string;
}

export interface BytesOptions {
  readonly max?: number;
}

export interface BytesSchema extends SchemaNode<Uint8Array> {
  readonly $ogSchema: "bytes";
  readonly max: number;
}

export interface LiteralSchema<V extends string | number | boolean> extends SchemaNode<V> {
  readonly $ogSchema: "literal";
  readonly value: V;
}

export interface EnumSchema<V extends readonly string[]> extends SchemaNode<V[number]> {
  readonly $ogSchema: "enum";
  readonly values: V;
}

export interface OptionalSchema<S extends SchemaNode> extends SchemaNode<unknown> {
  readonly $ogSchema: "optional";
  readonly inner: S;
}

export interface NullableSchema<S extends SchemaNode> extends SchemaNode<unknown> {
  readonly $ogSchema: "nullable";
  readonly inner: S;
}

export interface ArrayOptions {
  readonly min?: number;
  readonly max?: number;
}

export interface ArraySchema<S extends SchemaNode> extends SchemaNode<unknown> {
  readonly $ogSchema: "array";
  readonly item: S;
  readonly min?: number;
  readonly max: number;
}

export type ObjectShape = Readonly<Record<string, SchemaNode>>;

type OptionalKeys<M extends ObjectShape> = {
  [K in keyof M]: M[K] extends OptionalSchema<SchemaNode> ? K : never;
}[keyof M];

type RequiredKeys<M extends ObjectShape> = Exclude<keyof M, OptionalKeys<M>>;

export type InferObject<M extends ObjectShape> = {
  readonly [K in RequiredKeys<M>]: InferSchema<M[K]>;
} & {
  readonly [K in OptionalKeys<M>]?: Exclude<InferSchema<M[K]>, undefined>;
};

export interface ObjectSchema<M extends ObjectShape = ObjectShape> extends SchemaNode<unknown> {
  readonly $ogSchema: "object";
  readonly fields: M;
}

export interface RecordOptions {
  readonly maxKeys?: number;
  readonly maxKeyLength?: number;
}

export interface RecordSchema<S extends SchemaNode> extends SchemaNode<unknown> {
  readonly $ogSchema: "record";
  readonly value: S;
  readonly maxKeys: number;
  readonly maxKeyLength: number;
}

export type AnySchema =
  | BoolSchema
  | I32Schema
  | U32Schema
  | IntSchema
  | F64Schema
  | StrSchema
  | BytesSchema
  | LiteralSchema<string | number | boolean>
  | EnumSchema<readonly string[]>
  | OptionalSchema<SchemaNode>
  | NullableSchema<SchemaNode>
  | ArraySchema<SchemaNode>
  | ObjectSchema<ObjectShape>
  | RecordSchema<SchemaNode>;

export type InferSchema<S> =
  S extends BoolSchema ? boolean
  : S extends I32Schema ? number
  : S extends U32Schema ? number
  : S extends IntSchema ? number
  : S extends F64Schema ? number
  : S extends StrSchema ? string
  : S extends BytesSchema ? Uint8Array
  : S extends LiteralSchema<infer V> ? V
  : S extends EnumSchema<infer V> ? V[number]
  : S extends OptionalSchema<infer Inner> ? InferSchema<Inner> | undefined
  : S extends NullableSchema<infer Inner> ? InferSchema<Inner> | null
  : S extends ArraySchema<infer Item> ? readonly InferSchema<Item>[]
  : S extends ObjectSchema<infer M> ? InferObject<M>
  : S extends RecordSchema<infer V> ? Readonly<Record<string, InferSchema<V>>>
  : S extends SchemaNode<infer T> ? T
  : never;

export type SchemaInput = SchemaNode | ObjectShape;
export type InferSchemaInput<T extends SchemaInput> = T extends SchemaNode ? InferSchema<T> : T extends ObjectShape ? InferObject<T> : never;

function isSchemaNode(value: unknown): value is SchemaNode {
  return typeof value === "object" && value !== null && "$ogSchema" in value && typeof (value as { $ogSchema?: unknown }).$ogSchema === "string";
}

function normalizeSchema<T extends SchemaInput>(value: T): SchemaNode<InferSchemaInput<T>> {
  if (isSchemaNode(value)) return value as SchemaNode<InferSchemaInput<T>>;
  return s.object(value as ObjectShape) as unknown as SchemaNode<InferSchemaInput<T>>;
}

function cleanOptions<T extends Record<string, unknown>>(obj: T): Partial<T> {
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(obj)) {
    const v = obj[key];
    if (v !== undefined) out[key] = v;
  }
  return out as Partial<T>;
}

/** Zero-trust value schema builders shared by client/server contracts and DB columns. */
export const s = {
  bool(): BoolSchema {
    return Object.freeze({ $ogSchema: "bool" });
  },
  i32(options: IntRangeOptions = {}): I32Schema {
    return Object.freeze({ $ogSchema: "i32", ...cleanOptions({ min: options.min, max: options.max }) });
  },
  u32(options: IntRangeOptions = {}): U32Schema {
    return Object.freeze({ $ogSchema: "u32", ...cleanOptions({ min: options.min, max: options.max }) });
  },
  int(options: IntRangeOptions = {}): IntSchema {
    return Object.freeze({ $ogSchema: "int", ...cleanOptions({ min: options.min, max: options.max }) });
  },
  f64(options: IntRangeOptions = {}): F64Schema {
    return Object.freeze({ $ogSchema: "f64", ...cleanOptions({ min: options.min, max: options.max }) });
  },
  str(options: StrOptions = {}): StrSchema {
    return Object.freeze({
      $ogSchema: "str",
      max: options.max ?? 256,
      ...cleanOptions({ min: options.min, pattern: options.pattern }),
    });
  },
  bytes(options: BytesOptions = {}): BytesSchema {
    return Object.freeze({ $ogSchema: "bytes", max: options.max ?? 65536 });
  },
  literal<const V extends string | number | boolean>(value: V): LiteralSchema<V> {
    return Object.freeze({ $ogSchema: "literal", value });
  },
  enum<const V extends readonly [string, ...string[]]>(values: V): EnumSchema<V> {
    return Object.freeze({ $ogSchema: "enum", values: Object.freeze([...values]) as unknown as V });
  },
  optional<S extends SchemaNode>(inner: S): OptionalSchema<S> {
    return Object.freeze({ $ogSchema: "optional", inner });
  },
  nullable<S extends SchemaNode>(inner: S): NullableSchema<S> {
    return Object.freeze({ $ogSchema: "nullable", inner });
  },
  array<S extends SchemaNode>(item: S, options: ArrayOptions = {}): ArraySchema<S> {
    return Object.freeze({
      $ogSchema: "array",
      item,
      max: options.max ?? 100,
      ...cleanOptions({ min: options.min }),
    });
  },
  object<M extends ObjectShape>(fields: M): ObjectSchema<M> {
    return Object.freeze({ $ogSchema: "object", fields: Object.freeze({ ...fields }) });
  },
  record<S extends SchemaNode>(value: S, options: RecordOptions = {}): RecordSchema<S> {
    return Object.freeze({
      $ogSchema: "record",
      value,
      maxKeys: options.maxKeys ?? 64,
      maxKeyLength: options.maxKeyLength ?? 64,
    });
  },
} as const;

// ── Server RPC & notice contract ─────────────────────────────────────────

export interface RpcSpec<I extends SchemaNode = SchemaNode, O extends SchemaNode = SchemaNode> {
  readonly $ogRpc: "query" | "mutation" | "action";
  readonly input: I;
  readonly output: O;
}

export interface NoticeSpec<P extends SchemaNode = SchemaNode> {
  readonly $ogNotice: true;
  readonly payload: P;
}

export function query<I extends SchemaInput, O extends SchemaInput>(spec: {
  readonly input: I;
  readonly output: O;
}): RpcSpec<SchemaNode<InferSchemaInput<I>>, SchemaNode<InferSchemaInput<O>>> {
  return Object.freeze({
    $ogRpc: "query",
    input: normalizeSchema(spec.input),
    output: normalizeSchema(spec.output),
  });
}

export function mutation<I extends SchemaInput, O extends SchemaInput>(spec: {
  readonly input: I;
  readonly output: O;
}): RpcSpec<SchemaNode<InferSchemaInput<I>>, SchemaNode<InferSchemaInput<O>>> {
  return Object.freeze({
    $ogRpc: "mutation",
    input: normalizeSchema(spec.input),
    output: normalizeSchema(spec.output),
  });
}

export function action<I extends SchemaInput, O extends SchemaInput>(spec: {
  readonly input: I;
  readonly output: O;
}): RpcSpec<SchemaNode<InferSchemaInput<I>>, SchemaNode<InferSchemaInput<O>>> {
  return Object.freeze({
    $ogRpc: "action",
    input: normalizeSchema(spec.input),
    output: normalizeSchema(spec.output),
  });
}

export function notice<P extends SchemaInput>(payload: P): NoticeSpec<SchemaNode<InferSchemaInput<P>>> {
  return Object.freeze({
    $ogNotice: true,
    payload: normalizeSchema(payload),
  });
}

export interface ServerContractDef<
  Q extends Readonly<Record<string, RpcSpec>> = Readonly<Record<string, RpcSpec>>,
  M extends Readonly<Record<string, RpcSpec>> = Readonly<Record<string, RpcSpec>>,
  A extends Readonly<Record<string, RpcSpec>> = Readonly<Record<string, RpcSpec>>,
  N extends Readonly<Record<string, NoticeSpec>> = Readonly<Record<string, NoticeSpec>>,
> {
  readonly $ogKind: "server-contract";
  readonly queries: Q;
  readonly mutations: M;
  readonly actions: A;
  readonly notices: N;
}

export function defineContract<
  Q extends Readonly<Record<string, RpcSpec>> = {},
  M extends Readonly<Record<string, RpcSpec>> = {},
  A extends Readonly<Record<string, RpcSpec>> = {},
  N extends Readonly<Record<string, NoticeSpec>> = {},
>(def: {
  readonly queries?: Q;
  readonly mutations?: M;
  readonly actions?: A;
  readonly notices?: N;
}): ServerContractDef<Q, M, A, N> {
  return Object.freeze({
    $ogKind: "server-contract",
    queries: Object.freeze({ ...(def.queries ?? {}) }) as Q,
    mutations: Object.freeze({ ...(def.mutations ?? {}) }) as M,
    actions: Object.freeze({ ...(def.actions ?? {}) }) as A,
    notices: Object.freeze({ ...(def.notices ?? {}) }) as N,
  });
}

// ── Engine Database Schema ───────────────────────────────────────────────

export type ColumnKind = "id" | "bool" | "i32" | "u32" | "int" | "f64" | "str" | "bytes" | "json";

export interface ColumnSpec<
  T = unknown,
  Primary extends boolean = false,
  HasDefault extends boolean = false,
  Optional extends boolean = false,
> {
  readonly $ogColumn: ColumnKind;
  readonly primaryKey: Primary;
  readonly hasDefault: HasDefault;
  readonly optional: Optional;
  readonly default?: unknown;
  readonly max?: number;
  readonly min?: number;
  readonly schema?: SchemaNode;
  readonly __ogType?: T;
}

export type AnyColumnSpec = ColumnSpec<unknown, boolean, boolean, boolean>;

export interface ScalarColOptions<T, P extends boolean = false, D extends boolean = false> {
  readonly primaryKey?: P;
  readonly default?: T;
  readonly optional?: boolean;
  readonly min?: number;
  readonly max?: number;
  readonly __hasDefault?: D;
}

function makeCol<T, P extends boolean, D extends boolean, O extends boolean>(
  kind: ColumnKind,
  opts: {
    primaryKey?: P | undefined;
    default?: unknown;
    hasDefault: D;
    optional?: O | undefined;
    min?: number | undefined;
    max?: number | undefined;
    schema?: SchemaNode | undefined;
  },
): ColumnSpec<T, P, D, O> {
  return Object.freeze({
    $ogColumn: kind,
    primaryKey: Boolean(opts.primaryKey) as P,
    hasDefault: opts.hasDefault,
    optional: Boolean(opts.optional) as O,
    ...cleanOptions({
      default: opts.default,
      min: opts.min,
      max: opts.max,
      schema: opts.schema,
    }),
  }) as ColumnSpec<T, P, D, O>;
}

/** Declarative table column builders for `defineDatabase`. */
export const col = {
  /** Auto-generated time-ordered unique primary key string (UUIDv7). */
  id(): ColumnSpec<string, true, true, false> {
    return makeCol<string, true, true, false>("id", { primaryKey: true, hasDefault: true, max: 64 });
  },
  str<const P extends boolean = false, const O extends boolean = false, const D extends string | undefined = undefined>(
    options: { readonly primaryKey?: P; readonly default?: D; readonly optional?: O; readonly min?: number; readonly max?: number } = {},
  ): ColumnSpec<string, P, [D] extends [undefined] ? false : true, O> {
    const hasDefault = options.default !== undefined;
    return makeCol("str", {
      primaryKey: (options.primaryKey ?? false) as P,
      hasDefault: hasDefault as never,
      optional: (options.optional ?? false) as O,
      default: options.default,
      min: options.min,
      max: options.max ?? 256,
    });
  },
  bool<const O extends boolean = false, const D extends boolean | undefined = undefined>(
    options: { readonly default?: D; readonly optional?: O } = {},
  ): ColumnSpec<boolean, false, [D] extends [undefined] ? false : true, O> {
    const hasDefault = options.default !== undefined;
    return makeCol("bool", {
      primaryKey: false,
      hasDefault: hasDefault as never,
      optional: (options.optional ?? false) as O,
      default: options.default,
    });
  },
  i32<const P extends boolean = false, const O extends boolean = false, const D extends number | undefined = undefined>(
    options: { readonly primaryKey?: P; readonly default?: D; readonly optional?: O; readonly min?: number; readonly max?: number } = {},
  ): ColumnSpec<number, P, [D] extends [undefined] ? false : true, O> {
    const hasDefault = options.default !== undefined;
    return makeCol("i32", {
      primaryKey: (options.primaryKey ?? false) as P,
      hasDefault: hasDefault as never,
      optional: (options.optional ?? false) as O,
      default: options.default,
      min: options.min,
      max: options.max,
    });
  },
  u32<const P extends boolean = false, const O extends boolean = false, const D extends number | undefined = undefined>(
    options: { readonly primaryKey?: P; readonly default?: D; readonly optional?: O; readonly min?: number; readonly max?: number } = {},
  ): ColumnSpec<number, P, [D] extends [undefined] ? false : true, O> {
    const hasDefault = options.default !== undefined;
    return makeCol("u32", {
      primaryKey: (options.primaryKey ?? false) as P,
      hasDefault: hasDefault as never,
      optional: (options.optional ?? false) as O,
      default: options.default,
      min: options.min,
      max: options.max,
    });
  },
  int<const P extends boolean = false, const O extends boolean = false, const D extends number | undefined = undefined>(
    options: { readonly primaryKey?: P; readonly default?: D; readonly optional?: O; readonly min?: number; readonly max?: number } = {},
  ): ColumnSpec<number, P, [D] extends [undefined] ? false : true, O> {
    const hasDefault = options.default !== undefined;
    return makeCol("int", {
      primaryKey: (options.primaryKey ?? false) as P,
      hasDefault: hasDefault as never,
      optional: (options.optional ?? false) as O,
      default: options.default,
      min: options.min,
      max: options.max,
    });
  },
  f64<const O extends boolean = false, const D extends number | undefined = undefined>(
    options: { readonly default?: D; readonly optional?: O; readonly min?: number; readonly max?: number } = {},
  ): ColumnSpec<number, false, [D] extends [undefined] ? false : true, O> {
    const hasDefault = options.default !== undefined;
    return makeCol("f64", {
      primaryKey: false,
      hasDefault: hasDefault as never,
      optional: (options.optional ?? false) as O,
      default: options.default,
      min: options.min,
      max: options.max,
    });
  },
  bytes<const O extends boolean = false>(
    options: { readonly optional?: O; readonly max?: number } = {},
  ): ColumnSpec<Uint8Array, false, false, O> {
    return makeCol("bytes", {
      primaryKey: false,
      hasDefault: false,
      optional: (options.optional ?? false) as O,
      max: options.max ?? 65536,
    });
  },
  /** Schema-checked nested object column (stored as validated JSON/JSONB). */
  object<M extends ObjectShape, const O extends boolean = false, const D extends InferObject<M> | undefined = undefined>(
    fields: M,
    options: { readonly default?: D; readonly optional?: O } = {},
  ): ColumnSpec<InferObject<M>, false, [D] extends [undefined] ? false : true, O> {
    const hasDefault = options.default !== undefined;
    return makeCol("json", {
      primaryKey: false,
      hasDefault: hasDefault as never,
      optional: (options.optional ?? false) as O,
      default: options.default,
      schema: s.object(fields),
    });
  },
  /** Schema-checked nested array column (stored as validated JSON/JSONB). */
  array<S extends SchemaNode, const O extends boolean = false, const D extends readonly InferSchema<S>[] | undefined = undefined>(
    item: S,
    options: { readonly max?: number; readonly default?: D; readonly optional?: O } = {},
  ): ColumnSpec<readonly InferSchema<S>[], false, [D] extends [undefined] ? false : true, O> {
    const hasDefault = options.default !== undefined;
    return makeCol("json", {
      primaryKey: false,
      hasDefault: hasDefault as never,
      optional: (options.optional ?? false) as O,
      default: options.default,
      schema: s.array(item, options.max !== undefined ? { max: options.max } : {}),
    });
  },
} as const;

export interface IndexDef<Name extends string = string, Fields extends readonly string[] = readonly string[]> {
  readonly $ogIndex: true;
  readonly name: Name;
  readonly fields: Fields;
  readonly unique: boolean;
}

export function index<const Name extends string, const Fields extends readonly [string, ...string[]]>(
  name: Name,
  fields: Fields,
  options: { readonly unique?: boolean } = {},
): IndexDef<Name, Fields> {
  return Object.freeze({
    $ogIndex: true,
    name,
    fields: Object.freeze([...fields]) as unknown as Fields,
    unique: options.unique === true,
  });
}

export type ColumnsDef = Readonly<Record<string, AnyColumnSpec>>;

export interface TableDef<
  C extends ColumnsDef = ColumnsDef,
  I extends readonly IndexDef[] = readonly IndexDef[],
> {
  readonly $ogTable: true;
  readonly columns: C;
  readonly indexes: I;
}

export function table<
  C extends ColumnsDef,
  const I extends readonly IndexDef[] = readonly [],
>(columns: C, indexes?: I): TableDef<C, I> {
  return Object.freeze({
    $ogTable: true,
    columns: Object.freeze({ ...columns }),
    indexes: Object.freeze([...(indexes ?? [])]) as unknown as I,
  });
}

export interface DatabaseDef<T extends Readonly<Record<string, TableDef>> = Readonly<Record<string, TableDef>>> {
  readonly $ogKind: "server-database";
  readonly tables: T;
}

export function defineDatabase<T extends Readonly<Record<string, TableDef>>>(tables: T): DatabaseDef<T> {
  return Object.freeze({
    $ogKind: "server-database",
    tables: Object.freeze({ ...tables }),
  });
}

// ── Type inference helpers for Table rows & insert inputs ────────────────

type ColValue<C> = C extends ColumnSpec<infer T, boolean, boolean, infer O> ? ([O] extends [true] ? T | null : T) : never;

export type DbRow<T extends TableDef> = {
  readonly [K in keyof T["columns"]]: ColValue<T["columns"][K]>;
};

type InsertOptionalColKeys<C extends ColumnsDef> = {
  [K in keyof C]: C[K] extends ColumnSpec<unknown, boolean, infer D, infer O>
    ? [D] extends [true]
      ? K
      : [O] extends [true]
        ? K
        : never
    : never;
}[keyof C];

export type TableInsert<T extends TableDef> = {
  readonly [K in Exclude<keyof T["columns"], InsertOptionalColKeys<T["columns"]>>]: ColValue<T["columns"][K]>;
} & {
  readonly [K in InsertOptionalColKeys<T["columns"]>]?: ColValue<T["columns"][K]>;
};

export type PrimaryKeyField<T extends TableDef> = {
  [K in keyof T["columns"]]: T["columns"][K] extends ColumnSpec<unknown, infer P, boolean, boolean>
    ? [P] extends [true]
      ? K
      : never
    : never;
}[keyof T["columns"]];

export type PrimaryKeyType<T extends TableDef> = PrimaryKeyField<T> extends keyof T["columns"]
  ? ColValue<T["columns"][PrimaryKeyField<T>]>
  : string;

export type TablePatch<T extends TableDef> = {
  readonly [K in Exclude<keyof T["columns"], PrimaryKeyField<T>>]?: ColValue<T["columns"][K]>;
};
