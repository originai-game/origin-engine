// Typed client wrapper over `og.server`, safe to import in game code (Web
// Worker and native host). Projects with `server.contract` automatically
// augment `GeneratedServerQueries`, `GeneratedServerMutations`,
// `GeneratedServerActions`, and `GeneratedServerNotices` via `.og/types/server/index.d.ts`.

import { og } from "./index.ts";
import type { Result, ServerError, ServerInfo, WireValue, World } from "../types/index.d.ts";

/** Augmented by `.og/types/server/index.d.ts` from `project.ts`'s `server.contract`. */
export interface GeneratedServerQueries {}
/** Augmented by `.og/types/server/index.d.ts` from `project.ts`'s `server.contract`. */
export interface GeneratedServerMutations {}
/** Augmented by `.og/types/server/index.d.ts` from `project.ts`'s `server.contract`. */
export interface GeneratedServerActions {}
/** Augmented by `.og/types/server/index.d.ts` from `project.ts`'s `server.contract`. */
export interface GeneratedServerNotices {}

declare const SERVER_OUTPUT: unique symbol;

/** A server request number branded with its expected contract output type. */
export type ServerRequest<T = unknown> = number & { readonly [SERVER_OUTPUT]?: T };

export type TypedServerResult<T> =
  | { readonly request: number; readonly method: string; readonly kind: string; readonly ok: true; readonly data: T; readonly tick: number; readonly timeMs: number }
  | { readonly request: number; readonly method: string; readonly kind: string; readonly ok: false; readonly data: null; readonly error: ServerError; readonly tick: number; readonly timeMs: number };

type EntryOf<M, K extends keyof M> = M[K] extends { readonly input: infer I; readonly output: infer O } ? { readonly input: I; readonly output: O } : never;

type GeneratedNoticeUnion = keyof GeneratedServerNotices extends never
  ? { readonly notice: number; readonly name: string; readonly data: WireValue; readonly tick: number; readonly timeMs: number }
  : {
      [K in keyof GeneratedServerNotices & string]: {
        readonly notice: number;
        readonly name: K;
        readonly data: GeneratedServerNotices[K];
        readonly tick: number;
        readonly timeMs: number;
      };
    }[keyof GeneratedServerNotices & string];

type QueryMethod = keyof GeneratedServerQueries extends never ? string : keyof GeneratedServerQueries & string;
type MutationMethod = keyof GeneratedServerMutations extends never ? string : keyof GeneratedServerMutations & string;
type ActionMethod = keyof GeneratedServerActions extends never ? string : keyof GeneratedServerActions & string;

type QueryInput<K extends string> = K extends keyof GeneratedServerQueries ? EntryOf<GeneratedServerQueries, K>["input"] : WireValue;
type QueryOutput<K extends string> = K extends keyof GeneratedServerQueries ? EntryOf<GeneratedServerQueries, K>["output"] : WireValue;
type MutationInput<K extends string> = K extends keyof GeneratedServerMutations ? EntryOf<GeneratedServerMutations, K>["input"] : WireValue;
type MutationOutput<K extends string> = K extends keyof GeneratedServerMutations ? EntryOf<GeneratedServerMutations, K>["output"] : WireValue;
type ActionInput<K extends string> = K extends keyof GeneratedServerActions ? EntryOf<GeneratedServerActions, K>["input"] : WireValue;
type ActionOutput<K extends string> = K extends keyof GeneratedServerActions ? EntryOf<GeneratedServerActions, K>["output"] : WireValue;

/** Contract-typed wrapper around `og.server`. */
export const server = {
  query<K extends QueryMethod>(world: World, method: K, args: QueryInput<K>): Result<ServerRequest<QueryOutput<K>>> {
    return og.server.query(world, method, args as WireValue) as Result<ServerRequest<QueryOutput<K>>>;
  },
  mutate<K extends MutationMethod>(world: World, method: K, args: MutationInput<K>): Result<ServerRequest<MutationOutput<K>>> {
    return og.server.mutate(world, method, args as WireValue) as Result<ServerRequest<MutationOutput<K>>>;
  },
  action<K extends ActionMethod>(world: World, method: K, args: ActionInput<K>): Result<ServerRequest<ActionOutput<K>>> {
    return og.server.action(world, method, args as WireValue) as Result<ServerRequest<ActionOutput<K>>>;
  },
  result<T>(world: World, request: ServerRequest<T>): TypedServerResult<T> | null {
    const res = og.server.result(world, request);
    if (!res) return null;
    if (res.ok) {
      return { request: res.request, method: res.method, kind: res.kind, ok: true, data: res.data as T, tick: res.tick, timeMs: res.timeMs };
    }
    return {
      request: res.request,
      method: res.method,
      kind: res.kind,
      ok: false,
      data: null,
      error: res.error ?? { code: "failed", message: "server call failed", retryable: false },
      tick: res.tick,
      timeMs: res.timeMs,
    };
  },
  notice(world: World, notice: number): GeneratedNoticeUnion | null {
    const n = og.server.notice(world, notice);
    return (n ?? null) as GeneratedNoticeUnion | null;
  },
  info(world: World): ServerInfo {
    return og.server.info(world);
  },
};
