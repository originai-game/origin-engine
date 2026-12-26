// The game server host contract: what carries og.server's calls and notices
// between the engine and a standalone game server. The default, noServer,
// refuses every call; server-http.ts is the HTTP/WebSocket host for Bun,
// Node and the browser.

export type ServerCallKind = "query" | "mutation" | "action";

export interface ServerCall {
  readonly request: number;
  readonly kind: ServerCallKind;
  readonly method: string;
  readonly args: unknown;
  readonly idempotencyKey: string;
  readonly tick: number;
}

export type ServerAnswer = (
  | { readonly ok: true; readonly data: unknown }
  | { readonly ok: false; readonly error: { readonly code: string; readonly message: string; readonly retryable?: boolean } }
) & {
  readonly time?: number;
};

export interface ServerNoticePayload {
  readonly name: string;
  readonly data: unknown;
  readonly time?: number;
}

export interface ServerLink {
  readonly tick: number;
  answer(request: number, result: ServerAnswer): void;
  notify(notice: ServerNoticePayload): void;
  setHost(info: { readonly host: string; readonly connected: boolean; readonly player: string; readonly name: string }): void;
}

export interface ServerHost {
  readonly host: string;
  readonly connected: boolean;
  readonly player?: string;
  readonly name?: string;
  /** The names of the contract's actions, once the server has said them. */
  readonly actions?: readonly string[] | undefined;
  handle(calls: readonly ServerCall[], answer: (request: number, result: ServerAnswer) => void, link?: ServerLink): void;
  attach?(link: ServerLink): void;
  poll?(link: ServerLink): void;
  close?(): void;
}

export const noServer: ServerHost = {
  host: "none",
  connected: false,
  handle(calls, answer) {
    for (const c of calls) {
      answer(c.request, {
        ok: false,
        error: {
          code: "unavailable",
          message: "no game server is attached to this engine",
          retryable: false,
        },
      });
    }
  },
};
