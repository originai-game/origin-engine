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
export declare const server: {
  query<K extends QueryMethod>(world: World, method: K, args: QueryInput<K>): Result<ServerRequest<QueryOutput<K>>>;
  mutate<K extends MutationMethod>(world: World, method: K, args: MutationInput<K>): Result<ServerRequest<MutationOutput<K>>>;
  action<K extends ActionMethod>(world: World, method: K, args: ActionInput<K>): Result<ServerRequest<ActionOutput<K>>>;
  result<T>(world: World, request: ServerRequest<T>): TypedServerResult<T> | null;
  notice(world: World, notice: number): GeneratedNoticeUnion | null;
  info(world: World): ServerInfo;
};
