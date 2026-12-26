// Standalone Origin Engine game server runtime over Bun.serve + OGWire:
// - Strict query (read-only) / mutation (ACID + idempotency + transactional outbox)
//   / action (external I/O orchestrator) / cron (leased periodic mutation) model.
// - Zero-trust input and output validation from the shared contract schema.
// - Live handler hot-reload without closing DB or WebSocket connections.
// - Optional static web directory serving for single-command `og serve`.

import { decodeWire, encodeWire } from "../runtime/wire.ts";
import type {
  DatabaseDef,
  InferSchema,
  NoticeSpec,
  RpcSpec,
  ServerContractDef,
} from "../server-schema.ts";
import { type AuthConfig, ServerAuthenticator, type ServerPlayer, signWorldToken } from "./auth.ts";
import { PostgresStorageDriver } from "./db/postgres.ts";
import { SqliteStorageDriver } from "./db/sqlite.ts";
import {
  type ReadDatabaseClient,
  type StorageDriver,
  type WriteDatabaseClient,
  createDbProxy,
} from "./db/types.ts";
import { generateId } from "./db/uuidv7.ts";
import { ServerError } from "./error.ts";
import { validateValue } from "./validate.ts";

const OGWIRE_MIME = "application/x-ogwire";
const MAX_BODY_BYTES = 512 * 1024;
const IDEMPOTENCY_TTL_MS = 24 * 3600 * 1000;

type EmptyDb = DatabaseDef<{}>;
const EMPTY_DB: EmptyDb = Object.freeze({ $ogKind: "server-database", tables: Object.freeze({}) });

type RpcInput<R> = R extends RpcSpec<infer I, infer _O> ? InferSchema<I> : never;
type RpcOutput<R> = R extends RpcSpec<infer _I, infer O> ? InferSchema<O> : never;
type NoticePayload<N> = N extends NoticeSpec<infer P> ? InferSchema<P> : never;

export type NotifyFn<N extends Readonly<Record<string, NoticeSpec>>> = <K extends keyof N & string>(
  playerId: string | readonly string[] | "*",
  name: K,
  payload: NoticePayload<N[K]>,
) => void;

export interface QueryContext<D extends DatabaseDef> {
  readonly player: ServerPlayer;
  readonly db: ReadDatabaseClient<D>;
  readonly now: number;
}

export interface MutationContext<D extends DatabaseDef, N extends Readonly<Record<string, NoticeSpec>>> {
  readonly player: ServerPlayer;
  readonly db: WriteDatabaseClient<D>;
  readonly now: number;
  /** Enqueue a push notice; delivered only after the ACID transaction commits. */
  readonly notify: NotifyFn<N>;
  readonly id: () => string;
}

export interface ActionContext<
  Q extends Readonly<Record<string, RpcSpec>>,
  M extends Readonly<Record<string, RpcSpec>>,
  N extends Readonly<Record<string, NoticeSpec>>,
> {
  readonly player: ServerPlayer;
  readonly now: number;
  runQuery<K extends keyof Q & string>(method: K, input: RpcInput<Q[K]>): Promise<RpcOutput<Q[K]>>;
  runMutation<K extends keyof M & string>(method: K, input: RpcInput<M[K]>): Promise<RpcOutput<M[K]>>;
  readonly notify: NotifyFn<N>;
  readonly signWorldToken: (claims: { readonly audience: string; readonly world?: string; readonly kind?: number; readonly ttlSeconds?: number }) => string;
}

export interface CronDef<D extends DatabaseDef, N extends Readonly<Record<string, NoticeSpec>>> {
  readonly everyMs: number;
  readonly handler: (ctx: {
    readonly db: WriteDatabaseClient<D>;
    readonly now: number;
    readonly notify: NotifyFn<N>;
    readonly id: () => string;
  }) => Promise<void> | void;
}

export type QueryHandlers<Q extends Readonly<Record<string, RpcSpec>>, D extends DatabaseDef> = {
  readonly [K in keyof Q]: (ctx: QueryContext<D>, input: RpcInput<Q[K]>) => Promise<RpcOutput<Q[K]>> | RpcOutput<Q[K]>;
};

export type MutationHandlers<
  M extends Readonly<Record<string, RpcSpec>>,
  D extends DatabaseDef,
  N extends Readonly<Record<string, NoticeSpec>>,
> = {
  readonly [K in keyof M]: (ctx: MutationContext<D, N>, input: RpcInput<M[K]>) => Promise<RpcOutput<M[K]>> | RpcOutput<M[K]>;
};

export type ActionHandlers<
  A extends Readonly<Record<string, RpcSpec>>,
  Q extends Readonly<Record<string, RpcSpec>>,
  M extends Readonly<Record<string, RpcSpec>>,
  N extends Readonly<Record<string, NoticeSpec>>,
> = {
  readonly [K in keyof A]: (ctx: ActionContext<Q, M, N>, input: RpcInput<A[K]>) => Promise<RpcOutput<A[K]>> | RpcOutput<A[K]>;
};

export interface GameServerDef<
  Q extends Readonly<Record<string, RpcSpec>> = Readonly<Record<string, RpcSpec>>,
  M extends Readonly<Record<string, RpcSpec>> = Readonly<Record<string, RpcSpec>>,
  A extends Readonly<Record<string, RpcSpec>> = Readonly<Record<string, RpcSpec>>,
  N extends Readonly<Record<string, NoticeSpec>> = Readonly<Record<string, NoticeSpec>>,
  D extends DatabaseDef = DatabaseDef,
> {
  readonly $ogKind: "game-server";
  readonly contract: ServerContractDef<Q, M, A, N>;
  readonly db: D;
  readonly queries: QueryHandlers<Q, D>;
  readonly mutations: MutationHandlers<M, D, N>;
  readonly actions: ActionHandlers<A, Q, M, N>;
  readonly crons: Readonly<Record<string, CronDef<D, N>>>;
}

type HasKeys<T> = keyof T extends never ? false : true;

export type DefineServerInput<
  Q extends Readonly<Record<string, RpcSpec>>,
  M extends Readonly<Record<string, RpcSpec>>,
  A extends Readonly<Record<string, RpcSpec>>,
  N extends Readonly<Record<string, NoticeSpec>>,
  D extends DatabaseDef,
> = {
  readonly contract: ServerContractDef<Q, M, A, N>;
  readonly db?: D;
  readonly crons?: Readonly<Record<string, CronDef<D, N>>>;
} & (HasKeys<Q> extends true ? { readonly queries: QueryHandlers<Q, D> } : { readonly queries?: QueryHandlers<Q, D> })
  & (HasKeys<M> extends true ? { readonly mutations: MutationHandlers<M, D, N> } : { readonly mutations?: MutationHandlers<M, D, N> })
  & (HasKeys<A> extends true ? { readonly actions: ActionHandlers<A, Q, M, N> } : { readonly actions?: ActionHandlers<A, Q, M, N> });

/** Define a type-checked standalone Origin Engine game server. */
export function defineServer<
  Q extends Readonly<Record<string, RpcSpec>>,
  M extends Readonly<Record<string, RpcSpec>>,
  A extends Readonly<Record<string, RpcSpec>>,
  N extends Readonly<Record<string, NoticeSpec>>,
  D extends DatabaseDef = EmptyDb,
>(def: DefineServerInput<Q, M, A, N, D>): GameServerDef<Q, M, A, N, D> {
  const db = (def.db ?? EMPTY_DB) as D;
  const queries = (def.queries ?? {}) as QueryHandlers<Q, D>;
  const mutations = (def.mutations ?? {}) as MutationHandlers<M, D, N>;
  const actions = (def.actions ?? {}) as ActionHandlers<A, Q, M, N>;
  const crons = (def.crons ?? {}) as Readonly<Record<string, CronDef<D, N>>>;
  return Object.freeze({
    $ogKind: "game-server",
    contract: def.contract,
    db,
    queries,
    mutations,
    actions,
    crons,
  });
}

interface OutboxNotice {
  readonly target: string | readonly string[] | "*";
  readonly name: string;
  readonly data: unknown;
}

interface WsData {
  player: ServerPlayer;
}

interface BunSocket {
  readonly data: WsData;
  send(data: Uint8Array): void;
  close(code?: number, reason?: string): void;
}

interface BunServerHandle {
  readonly port: number;
  stop(closeActiveConnections?: boolean): void;
}

interface BunRuntime {
  serve(options: {
    port: number;
    hostname: string;
    idleTimeout?: number;
    fetch(req: Request, server: { upgrade(req: Request, opts: { data: WsData }): boolean }): Response | undefined | Promise<Response | undefined>;
    websocket: {
      open(ws: BunSocket): void;
      message(ws: BunSocket, data: string | Uint8Array): void;
      close(ws: BunSocket): void;
    };
  }): BunServerHandle;
}

export interface AnyGameServerDef {
  readonly $ogKind: "game-server";
  readonly contract: ServerContractDef;
  readonly db: DatabaseDef;
  readonly queries: Readonly<Record<string, (ctx: never, input: never) => unknown>>;
  readonly mutations: Readonly<Record<string, (ctx: never, input: never) => unknown>>;
  readonly actions: Readonly<Record<string, (ctx: never, input: never) => unknown>>;
  readonly crons: Readonly<Record<string, { readonly everyMs: number; readonly handler: (ctx: never) => Promise<void> | void }>>;
}

export interface StartGameServerOptions {
  readonly server: AnyGameServerDef;
  readonly port?: number;
  readonly host?: string;
  /** SQLite file path (`:memory:` if omitted and no databaseUrl/driver given). */
  readonly dbPath?: string;
  /** PostgreSQL connection URL (activates built-in Bun.sql Postgres driver). */
  readonly databaseUrl?: string;
  /** Explicit custom StorageDriver instance. */
  readonly driver?: StorageDriver;
  readonly allowDataLoss?: boolean;
  readonly auth?: AuthConfig;
  /** Optional HS256 secret used by `ctx.signWorldToken(...)`. */
  readonly worldSecret?: Uint8Array;
  /** Optional controllable clock (ms since epoch) for deterministic tests. */
  readonly clock?: () => number;
  /** Optional handler for non-`/_server` HTTP requests (used by `og serve` static host). */
  readonly fallbackFetch?: (req: Request) => Response | Promise<Response>;
  /** Start background cron timers automatically (default true). */
  readonly startCrons?: boolean;
  /** Prefix path under which `/_server` routes live (default `/_server`). */
  readonly prefix?: string;
}

export interface RunningGameServer {
  readonly port: number;
  readonly host: string;
  readonly url: string;
  readonly driver: StorageDriver;
  readonly auth: ServerAuthenticator;
  /** Hot-swap server handlers and safely sync schema without closing DB or sockets. */
  reload(next: AnyGameServerDef, options?: { readonly allowDataLoss?: boolean }): Promise<void>;
  /** Execute a contract call directly in-process (for tests / playtests). */
  callAs(
    player: ServerPlayer,
    kind: "query" | "mutation" | "action",
    method: string,
    args?: unknown,
    idempotencyKey?: string,
  ): Promise<{ readonly ok: true; readonly data: unknown; readonly time: number } | { readonly ok: false; readonly error: { readonly code: string; readonly message: string; readonly retryable: boolean }; readonly time: number }>;
  /** Trigger a named cron job immediately (respecting lease). */
  runCron(name: string): Promise<boolean>;
  /** Advance or override the server clock (returns current clock ms). */
  now(): number;
  stop(): Promise<void>;
}

async function readBodyBounded(req: Request, maxBytes: number): Promise<Uint8Array> {
  const cl = req.headers.get("content-length");
  if (cl !== null) {
    const parsed = Number(cl);
    if (Number.isFinite(parsed) && parsed > maxBytes) {
      throw new ServerError("too_large", `request exceeds ${maxBytes} bytes`);
    }
  }
  const stream = req.body;
  if (!stream) return new Uint8Array(0);
  const reader = stream.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      if (!value) continue;
      total += value.byteLength;
      if (total > maxBytes) {
        await reader.cancel().catch(() => {});
        throw new ServerError("too_large", `request exceeds ${maxBytes} bytes`);
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }
  if (chunks.length === 0) return new Uint8Array(0);
  if (chunks.length === 1) return chunks[0]!;
  const out = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return out;
}

function wireResponse(value: unknown, status = 200): Response {
  return new Response(encodeWire(value) as BodyInit, {
    status,
    headers: {
      "content-type": OGWIRE_MIME,
      "cache-control": "no-store",
    },
  });
}

function errorToEnvelope(err: unknown, now: number): {
  readonly ok: false;
  readonly error: { readonly code: string; readonly message: string; readonly retryable: boolean };
  readonly time: number;
} {
  if (err instanceof ServerError) {
    return {
      ok: false,
      error: { code: err.code, message: err.message, retryable: err.retryable },
      time: now,
    };
  }
  const msg = err instanceof Error ? err.message : String(err);
  return {
    ok: false,
    error: { code: "failed", message: msg, retryable: false },
    time: now,
  };
}

function httpStatusForError(code: string): number {
  switch (code) {
    case "unauthorized": return 401;
    case "invalid": return 400;
    case "not_found": return 404;
    case "conflict": return 409;
    case "too_large": return 413;
    case "rate_limited": return 429;
    case "unavailable": return 503;
    default: return 500;
  }
}

export async function startGameServer(options: StartGameServerOptions): Promise<RunningGameServer> {
  let active: AnyGameServerDef = options.server;
  const host = options.host ?? "127.0.0.1";
  const prefix = (options.prefix ?? "/_server").replace(/\/+$/, "");
  const nowFn = options.clock ?? (() => Date.now());
  const holderId = `srv_${generateId(nowFn()).slice(0, 12)}`;

  const driver: StorageDriver = options.driver
    ?? (options.databaseUrl
      ? new PostgresStorageDriver(options.databaseUrl)
      : new SqliteStorageDriver({ filename: options.dbPath ?? ":memory:" }));

  await driver.initSchema(active.db, { ...(options.allowDataLoss !== undefined ? { allowDataLoss: options.allowDataLoss } : {}) });

  const auth = new ServerAuthenticator({
    ...options.auth,
    nowMs: nowFn,
  });

  const socketsByPlayer = new Map<string, Set<BunSocket>>();
  const cronTimers: ReturnType<typeof setInterval>[] = [];

  function prepareNotice(
    contract: ServerContractDef,
    target: string | readonly string[] | "*",
    name: string,
    payload: unknown,
  ): OutboxNotice {
    const spec = Object.hasOwn(contract.notices, name) ? contract.notices[name] : undefined;
    if (!spec) {
      throw new ServerError("invalid", `unknown notice '${name}'`);
    }
    let clonedTarget: string | readonly string[] | "*";
    if (typeof target === "string") {
      clonedTarget = target;
    } else if (Array.isArray(target) && target.every((id) => typeof id === "string")) {
      clonedTarget = [...target];
    } else {
      throw new ServerError("invalid", `notice.${name}: target must be a player id, string[], or '*'`);
    }
    const validated = validateValue(spec.payload, payload, `notice.${name}`);
    return { target: clonedTarget, name, data: structuredClone(validated) };
  }

  function dispatchNotices(notices: readonly OutboxNotice[]): void {
    if (notices.length === 0) return;
    const now = nowFn();
    for (const n of notices) {
      const frame = encodeWire({ type: "notice", name: n.name, data: n.data, time: now });
      const send = (ws: BunSocket): void => {
        try {
          ws.send(frame);
        } catch {
          // Isolate broken/closed sockets so remaining recipients still receive the notice.
        }
      };
      if (n.target === "*") {
        for (const set of socketsByPlayer.values()) {
          for (const ws of set) send(ws);
        }
      } else {
        const ids = typeof n.target === "string" ? [n.target] : n.target;
        for (const pid of ids) {
          const set = socketsByPlayer.get(pid);
          if (!set) continue;
          for (const ws of set) send(ws);
        }
      }
    }
  }

  function validateContractCoverage(def: AnyGameServerDef): void {
    for (const name of Object.keys(def.contract.queries)) {
      if (typeof def.queries[name] !== "function") {
        throw new Error(`server missing query handler for contract method '${name}'`);
      }
    }
    for (const name of Object.keys(def.contract.mutations)) {
      if (typeof def.mutations[name] !== "function") {
        throw new Error(`server missing mutation handler for contract method '${name}'`);
      }
    }
    for (const name of Object.keys(def.contract.actions)) {
      if (typeof def.actions[name] !== "function") {
        throw new Error(`server missing action handler for contract method '${name}'`);
      }
    }
  }

  validateContractCoverage(active);

  async function executeQuery(player: ServerPlayer, method: string, rawArgs: unknown): Promise<unknown> {
    const current = active;
    const spec = Object.hasOwn(current.contract.queries, method) ? current.contract.queries[method] : undefined;
    const handler = Object.hasOwn(current.queries, method)
      ? (current.queries[method] as ((ctx: unknown, input: unknown) => unknown) | undefined)
      : undefined;
    if (!spec || !handler) throw new ServerError("not_found", `unknown query '${method}'`);
    const cleanInput = validateValue(spec.input, rawArgs ?? {}, `${method}.input`);
    const result = await driver.read(current.db, async (ops) => {
      const dbProxy = createDbProxy(current.db, ops, false, nowFn);
      return handler({ player, db: dbProxy, now: nowFn() }, cleanInput);
    });
    return validateValue(spec.output, result, `${method}.output`);
  }

  async function executeMutation(
    player: ServerPlayer,
    method: string,
    rawArgs: unknown,
    idempotencyKey?: string,
  ): Promise<{ readonly data: unknown; readonly cachedEnvelope?: Uint8Array }> {
    const current = active;
    const spec = Object.hasOwn(current.contract.mutations, method) ? current.contract.mutations[method] : undefined;
    const handler = Object.hasOwn(current.mutations, method)
      ? (current.mutations[method] as ((ctx: unknown, input: unknown) => unknown) | undefined)
      : undefined;
    if (!spec || !handler) throw new ServerError("not_found", `unknown mutation '${method}'`);
    const cleanInput = validateValue(spec.input, rawArgs ?? {}, `${method}.input`);
    const key = idempotencyKey && idempotencyKey.length > 0 && idempotencyKey.length <= 128 ? `${method}:${idempotencyKey}` : null;

    const outcome = await driver.write(current.db, async (ops) => {
      if (key) {
        const cached = await ops.idempotencyGet(player.id, key, nowFn());
        if (cached) return { data: null as unknown, cachedEnvelope: cached, outbox: [] as OutboxNotice[] };
      }
      const outbox: OutboxNotice[] = [];
      const dbProxy = createDbProxy(current.db, ops, true, nowFn);
      const notify: NotifyFn<Record<string, NoticeSpec>> = (target, name, payload) => {
        outbox.push(prepareNotice(current.contract, target, name, payload));
      };
      const rawOut = await handler(
        { player, db: dbProxy, now: nowFn(), notify, id: () => generateId(nowFn()) },
        cleanInput,
      );
      const cleanOut = validateValue(spec.output, rawOut, `${method}.output`);
      if (key) {
        const envelope = encodeWire({ ok: true, data: cleanOut, time: nowFn() });
        await ops.idempotencySet(player.id, key, envelope, nowFn() + IDEMPOTENCY_TTL_MS);
      }
      return { data: cleanOut, outbox };
    });

    // Transactional outbox: notices fire ONLY after the ACID transaction committed.
    if (!outcome.cachedEnvelope && outcome.outbox.length > 0) {
      dispatchNotices(outcome.outbox);
    }
    return outcome.cachedEnvelope
      ? { data: outcome.data, cachedEnvelope: outcome.cachedEnvelope }
      : { data: outcome.data };
  }

  async function executeAction(player: ServerPlayer, method: string, rawArgs: unknown): Promise<unknown> {
    const current = active;
    const spec = Object.hasOwn(current.contract.actions, method) ? current.contract.actions[method] : undefined;
    const handler = Object.hasOwn(current.actions, method)
      ? (current.actions[method] as ((ctx: unknown, input: unknown) => unknown) | undefined)
      : undefined;
    if (!spec || !handler) throw new ServerError("not_found", `unknown action '${method}'`);
    const cleanInput = validateValue(spec.input, rawArgs ?? {}, `${method}.input`);
    const outbox: OutboxNotice[] = [];
    const notify: NotifyFn<Record<string, NoticeSpec>> = (target, name, payload) => {
      outbox.push(prepareNotice(current.contract, target, name, payload));
    };
    const rawOut = await handler(
      {
        player,
        now: nowFn(),
        runQuery: (qName: string, qInput: unknown) => executeQuery(player, qName, qInput),
        runMutation: async (mName: string, mInput: unknown) => {
          const r = await executeMutation(player, mName, mInput);
          return r.data;
        },
        notify,
        signWorldToken: (claims: { readonly audience: string; readonly world?: string; readonly kind?: number; readonly ttlSeconds?: number }) => {
          if (!options.worldSecret) {
            throw new ServerError("unavailable", "no worldSecret configured on this server");
          }
          return signWorldToken(options.worldSecret, {
            audience: claims.audience,
            sub: player.id,
            name: player.name,
            ...(claims.world !== undefined ? { world: claims.world } : {}),
            ...(claims.kind !== undefined ? { kind: claims.kind } : {}),
            ...(claims.ttlSeconds !== undefined ? { ttlSeconds: claims.ttlSeconds } : {}),
            nowMs: nowFn(),
          });
        },
      },
      cleanInput,
    );
    const cleanOut = validateValue(spec.output, rawOut, `${method}.output`);
    if (outbox.length > 0) dispatchNotices(outbox);
    return cleanOut;
  }

  async function callAs(
    player: ServerPlayer,
    kind: "query" | "mutation" | "action",
    method: string,
    args: unknown = {},
    idempotencyKey?: string,
  ): Promise<
    | { readonly ok: true; readonly data: unknown; readonly time: number }
    | { readonly ok: false; readonly error: { readonly code: string; readonly message: string; readonly retryable: boolean }; readonly time: number }
  > {
    try {
      if (kind === "query") {
        const data = await executeQuery(player, method, args);
        return { ok: true, data, time: nowFn() };
      }
      if (kind === "mutation") {
        const r = await executeMutation(player, method, args, idempotencyKey);
        if (r.cachedEnvelope) {
          return decodeWire(r.cachedEnvelope);
        }
        return { ok: true, data: r.data, time: nowFn() };
      }
      if (kind === "action") {
        const data = await executeAction(player, method, args);
        return { ok: true, data, time: nowFn() };
      }
      throw new ServerError("invalid", `unknown call kind '${String(kind)}'`);
    } catch (err) {
      return errorToEnvelope(err, nowFn());
    }
  }

  async function runCron(name: string): Promise<boolean> {
    const current = active;
    const cron = Object.hasOwn(current.crons, name) ? current.crons[name] : undefined;
    if (!cron) return false;
    const now = nowFn();
    const leased = await driver.acquireLease(`cron:${name}`, holderId, Math.max(1000, Math.floor(cron.everyMs * 0.9)), now);
    if (!leased) return false;
    const cronHandler = cron.handler as (ctx: unknown) => Promise<void> | void;
    const { outbox } = await driver.write(current.db, async (ops) => {
      const outbox: OutboxNotice[] = [];
      const dbProxy = createDbProxy(current.db, ops, true, nowFn);
      const notify: NotifyFn<Record<string, NoticeSpec>> = (target, nName, payload) => {
        outbox.push(prepareNotice(current.contract, target, nName, payload));
      };
      await cronHandler({ db: dbProxy, now: nowFn(), notify, id: () => generateId(nowFn()) });
      return { data: undefined, outbox };
    });
    if (outbox.length > 0) dispatchNotices(outbox);
    return true;
  }

  function restartCronTimers(): void {
    for (const t of cronTimers.splice(0)) clearInterval(t);
    if (options.startCrons === false) return;
    for (const [name, cron] of Object.entries(active.crons)) {
      if (!Number.isFinite(cron.everyMs) || cron.everyMs < 50) continue;
      cronTimers.push(
        setInterval(() => {
          void runCron(name).catch((e) => {
            process.stderr.write(`[server] cron '${name}' failed: ${e instanceof Error ? e.message : String(e)}\n`);
          });
        }, cron.everyMs),
      );
    }
    // Periodic cleanup of expired idempotency entries (every 10 min).
    cronTimers.push(
      setInterval(() => {
        void driver.pruneIdempotency(nowFn()).catch(() => {});
      }, 600_000),
    );
  }

  restartCronTimers();

  /** What a socket hears when it opens and when a reload changed the contract. */
  const hello = (player: ServerPlayer): Uint8Array =>
    encodeWire({ type: "hello", player: player.id, displayName: player.name, actions: Object.keys(active.contract.actions), time: nowFn() });

  const bunRuntime = (globalThis as unknown as { Bun: BunRuntime }).Bun;
  const bunServer = bunRuntime.serve({
    port: options.port ?? 0,
    hostname: host,
    idleTimeout: 0,
    async fetch(req, srv) {
      const url = new URL(req.url);
      const pathname = url.pathname;
      const tail = pathname === prefix ? "" : pathname.startsWith(`${prefix}/`) ? pathname.slice(prefix.length) : null;

      if (tail === null) {
        if (options.fallbackFetch) return options.fallbackFetch(req);
        return new Response("not found", { status: 404 });
      }

      if (tail === "/health" && req.method === "GET") {
        return Response.json(
          {
            ok: true,
            db: driver.kind,
            auth: auth.mode,
            queries: Object.keys(active.contract.queries),
            mutations: Object.keys(active.contract.mutations),
            actions: Object.keys(active.contract.actions),
            notices: Object.keys(active.contract.notices),
          },
          { headers: { "cache-control": "no-store" } },
        );
      }

      if (tail === "/ws" && req.method === "GET") {
        const token = url.searchParams.get("token") ?? "";
        try {
          const player = await auth.verifyToken(token);
          if (srv.upgrade(req, { data: { player } })) return undefined;
          return new Response("expected WebSocket upgrade", { status: 426 });
        } catch (err) {
          const env = errorToEnvelope(err, nowFn());
          return wireResponse(env, httpStatusForError(env.error.code));
        }
      }

      if (tail === "/session" && req.method === "POST") {
        try {
          const buf = await readBodyBounded(req, 8192);
          const body = buf.byteLength > 0 ? decodeWire<{ player?: string; name?: string }>(buf) : {};
          const issued = auth.issueSession(body);
          return wireResponse({
            ok: true,
            token: issued.token,
            player: issued.player.id,
            name: issued.player.name,
            actions: Object.keys(active.contract.actions),
            time: nowFn(),
          });
        } catch (err) {
          const env = errorToEnvelope(err, nowFn());
          return wireResponse(env, httpStatusForError(env.error.code));
        }
      }

      if (tail === "/rpc" && req.method === "POST") {
        const authHeader = req.headers.get("authorization") ?? "";
        const token = authHeader.startsWith("Bearer ") ? authHeader.slice(7).trim() : "";
        let player: ServerPlayer;
        try {
          player = await auth.verifyToken(token);
        } catch (err) {
          const env = errorToEnvelope(err, nowFn());
          return wireResponse(env, httpStatusForError(env.error.code));
        }
        let buf: Uint8Array;
        try {
          buf = await readBodyBounded(req, MAX_BODY_BYTES);
        } catch (err) {
          const env = errorToEnvelope(err, nowFn());
          return wireResponse(env, httpStatusForError(env.error.code));
        }
        let decoded: { kind?: string; method?: string; args?: unknown; idempotencyKey?: string };
        try {
          decoded = decodeWire(buf);
        } catch (err) {
          return wireResponse(errorToEnvelope(new ServerError("invalid", `malformed OGWire body: ${err instanceof Error ? err.message : String(err)}`), nowFn()), 400);
        }
        const kind = decoded.kind;
        const method = decoded.method;
        if ((kind !== "query" && kind !== "mutation" && kind !== "action") || typeof method !== "string") {
          return wireResponse(errorToEnvelope(new ServerError("invalid", "expected { kind, method, args }"), nowFn()), 400);
        }
        const result = await callAs(player, kind, method, decoded.args, decoded.idempotencyKey);
        const status = result.ok ? 200 : httpStatusForError(result.error.code);
        return wireResponse({ ...result, player: player.id, name: player.name }, status);
      }

      return new Response("not found", { status: 404 });
    },
    websocket: {
      open(ws) {
        const pid = ws.data.player.id;
        let set = socketsByPlayer.get(pid);
        if (!set) {
          set = new Set();
          socketsByPlayer.set(pid, set);
        }
        set.add(ws);
        ws.send(hello(ws.data.player));
      },
      message(_ws, _data) {
        /* Server push channel is server -> client only. */
      },
      close(ws) {
        const pid = ws.data.player.id;
        const set = socketsByPlayer.get(pid);
        if (!set) return;
        set.delete(ws);
        if (set.size === 0) socketsByPlayer.delete(pid);
      },
    },
  });

  const displayHost = host === "0.0.0.0" ? "127.0.0.1" : host;
  const baseUrl = `http://${displayHost}:${bunServer.port}`;

  return {
    port: bunServer.port,
    host,
    url: baseUrl,
    driver,
    auth,
    async reload(next, reloadOpts) {
      validateContractCoverage(next);
      await driver.initSchema(next.db, {
        ...(reloadOpts?.allowDataLoss !== undefined ? { allowDataLoss: reloadOpts.allowDataLoss } : {}),
      });
      active = next;
      restartCronTimers();
      for (const set of socketsByPlayer.values()) {
        for (const ws of set) {
          try {
            ws.send(hello(ws.data.player));
          } catch {
            // A closing socket hears it when it reconnects.
          }
        }
      }
    },
    callAs,
    runCron,
    now: nowFn,
    async stop() {
      for (const t of cronTimers.splice(0)) clearInterval(t);
      bunServer.stop(true);
      socketsByPlayer.clear();
      await driver.close();
    },
  };
}
