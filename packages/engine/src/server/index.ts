/// <reference path="../env.d.ts" />
// `@origingame/engine/server`: standalone TypeScript game server & database runtime on Bun.

export { ServerError, SERVER_ERROR_CODES, isRetryableServerError, type ServerErrorCode } from "./error.ts";
export { validateValue } from "./validate.ts";
export { ServerAuthenticator, loadOrCreateSecret, signHs256Jwt, signWorldToken, type AuthConfig, type AuthMode, type ServerPlayer } from "./auth.ts";
export { generateId } from "./db/uuidv7.ts";
export { diffSchema, snapshotDatabase, describeChange, type ColumnSnapshot, type DatabaseSnapshot, type IndexSnapshot, type SchemaChange, type SchemaDiff, type TableSnapshot } from "./db/schema-diff.ts";
export {
  MAX_QUERY_LIMIT,
  type CompiledIndexQuery,
  type IndexCondition,
  type IndexConditionOp,
  type IndexQuery,
  type IndexRangeBounds,
  type IndexRangeBuilder,
  type IndexRangeTerminal,
  type PageResult,
  type ReadDatabaseClient,
  type ReadTableClient,
  type SortOrder,
  type StorageDriver,
  type StorageSchemaOptions,
  type StorageTxOps,
  type WriteDatabaseClient,
  type WriteTableClient,
} from "./db/types.ts";
export { SqliteStorageDriver, type SqliteDriverOptions } from "./db/sqlite.ts";
export { PostgresStorageDriver } from "./db/postgres.ts";
export {
  defineServer,
  startGameServer,
  type ActionContext,
  type ActionHandlers,
  type AnyGameServerDef,
  type CronDef,
  type DefineServerInput,
  type GameServerDef,
  type MutationContext,
  type MutationHandlers,
  type NotifyFn,
  type QueryContext,
  type QueryHandlers,
  type RunningGameServer,
  type StartGameServerOptions,
} from "./runtime.ts";
