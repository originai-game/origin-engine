// The game server host contract: what carries og.server's calls and notices
// between the engine and a standalone game server (`og dev`, `og serve`,
// `og test`, or a self-hosted server). Uses OGWire binary framing over HTTP
// POST (`/_server/rpc`) and WebSocket (`/_server/ws`), with standalone signed
// session tokens (`/_server/session`) or caller-supplied bearer tokens.

import { decodeWire, encodeWire } from "./runtime/wire.ts";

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

export interface HttpServerOptions {
  /** Pre-issued bearer token (external auth / tests). Absent: acquires a standalone session token. */
  readonly token?: string;
  /** Optional dev player id/name hint when acquiring a standalone session. */
  readonly player?: string;
  /** Optional browser localStorage key for persisting the standalone session token. */
  readonly storageKey?: string;
  /** Disable WebSocket notice channel (e.g. headless short-lived runs). */
  readonly notices?: boolean;
}

interface FetchLikeResponse {
  readonly ok: boolean;
  readonly status: number;
  arrayBuffer(): Promise<ArrayBuffer>;
}

type FetchLike = (url: string, init: { method: string; headers?: Record<string, string>; body?: Uint8Array | string }) => Promise<FetchLikeResponse>;

interface WebSocketLike {
  binaryType: string;
  onopen: (() => void) | null;
  onmessage: ((ev: { data: unknown }) => void) | null;
  onclose: (() => void) | null;
  onerror: (() => void) | null;
  close(): void;
}

type WebSocketCtor = new (url: string) => WebSocketLike;

const OGWIRE_MIME = "application/x-ogwire";

function normalizeBase(url: string): string {
  const trimmed = url.replace(/\/+$/, "");
  return trimmed.endsWith("/_server") ? trimmed : `${trimmed}/_server`;
}

function toWsUrl(httpBase: string, token: string): string {
  const wsBase = httpBase.replace(/^https:\/\//, "wss://").replace(/^http:\/\//, "ws://");
  return `${wsBase}/ws?token=${encodeURIComponent(token)}`;
}

function readStoredToken(key: string | undefined): string | null {
  if (!key) return null;
  try {
    const ls = (globalThis as { localStorage?: { getItem(k: string): string | null } }).localStorage;
    return ls?.getItem(key) ?? null;
  } catch {
    return null;
  }
}

function writeStoredToken(key: string | undefined, value: string): void {
  if (!key) return;
  try {
    const ls = (globalThis as { localStorage?: { setItem(k: string, v: string): void } }).localStorage;
    ls?.setItem(key, value);
  } catch {
    /* ignore storage failures */
  }
}

function toUint8Array(data: unknown): Uint8Array | null {
  if (data instanceof Uint8Array) return data;
  if (data instanceof ArrayBuffer) return new Uint8Array(data);
  return null;
}

/**
 * Connects `og.server` to a standalone Origin Engine game server over HTTP
 * (`POST /_server/rpc`) and WebSocket (`/_server/ws`), using OGWire binary
 * payloads and automatic standalone session authentication.
 */
export function httpServerHost(baseUrl: string, options: HttpServerOptions = {}): ServerHost {
  const base = normalizeBase(baseUrl);
  const getFetch = (): FetchLike => (globalThis as unknown as { fetch: FetchLike }).fetch;
  const getWebSocket = (): WebSocketCtor | undefined => (globalThis as unknown as { WebSocket?: WebSocketCtor }).WebSocket;

  let token: string | null = options.token ?? readStoredToken(options.storageKey);
  let player = "";
  let name = "";
  let connected = false;
  let closed = false;
  let linkRef: ServerLink | undefined;
  let ws: WebSocketLike | null = null;
  let reconnectTimer: ReturnType<typeof setTimeout> | undefined;
  let reconnectDelay = 250;
  let sessionPromise: Promise<string | null> | null = null;

  const publishHost = () => {
    linkRef?.setHost({ host: "http", connected, player, name });
  };

  async function ensureSession(): Promise<string | null> {
    if (token) return token;
    if (sessionPromise) return sessionPromise;
    sessionPromise = (async () => {
      try {
        const res = await getFetch()(`${base}/session`, {
          method: "POST",
          headers: { "content-type": OGWIRE_MIME },
          body: encodeWire({ ...(options.player ? { player: options.player } : {}) }),
        });
        if (!res.ok) return null;
        const decoded = decodeWire<{ ok?: boolean; token?: string; player?: string; name?: string }>(new Uint8Array(await res.arrayBuffer()));
        if (decoded?.ok && typeof decoded.token === "string") {
          token = decoded.token;
          player = typeof decoded.player === "string" ? decoded.player : "";
          name = typeof decoded.name === "string" ? decoded.name : "";
          connected = true;
          writeStoredToken(options.storageKey, token);
          publishHost();
          if (options.notices !== false) connectWs();
          return token;
        }
        return null;
      } catch {
        return null;
      } finally {
        sessionPromise = null;
      }
    })();
    return sessionPromise;
  }

  function connectWs(): void {
    if (closed || !token || ws) return;
    const WS = getWebSocket();
    if (!WS) return;
    try {
      const sock = new WS(toWsUrl(base, token));
      sock.binaryType = "arraybuffer";
      ws = sock;
      sock.onopen = () => {
        reconnectDelay = 250;
        connected = true;
        publishHost();
      };
      sock.onmessage = (ev) => {
        const bytes = toUint8Array(ev.data);
        if (!bytes) return;
        try {
          const msg = decodeWire<{ type?: string; name?: string; data?: unknown; time?: number; player?: string; displayName?: string }>(bytes);
          if (msg?.type === "hello") {
            if (typeof msg.player === "string") player = msg.player;
            if (typeof msg.displayName === "string") name = msg.displayName;
            connected = true;
            publishHost();
          } else if (msg?.type === "notice" && typeof msg.name === "string") {
            linkRef?.notify({
              name: msg.name,
              data: msg.data ?? null,
              ...(typeof msg.time === "number" ? { time: msg.time } : {}),
            });
          }
        } catch {
          /* ignore malformed notice frames */
        }
      };
      sock.onclose = () => {
        if (ws === sock) ws = null;
        if (closed) return;
        connected = false;
        publishHost();
        const delay = reconnectDelay;
        reconnectDelay = Math.min(4000, reconnectDelay * 2);
        reconnectTimer = setTimeout(() => {
          reconnectTimer = undefined;
          connectWs();
        }, delay);
      };
      sock.onerror = () => {
        /* onclose handles reconnect */
      };
    } catch {
      ws = null;
    }
  }

  async function dispatchCall(call: ServerCall, answer: (request: number, result: ServerAnswer) => void): Promise<void> {
    const tok = await ensureSession();
    if (!tok) {
      answer(call.request, {
        ok: false,
        error: { code: "offline", message: "could not establish a game server session", retryable: true },
      });
      return;
    }
    const headers: Record<string, string> = {
      "content-type": OGWIRE_MIME,
      authorization: `Bearer ${tok}`,
      ...(options.player ? { "x-og-player": options.player } : {}),
    };
    const body = encodeWire({
      kind: call.kind,
      method: call.method,
      args: call.args ?? {},
      idempotencyKey: call.idempotencyKey,
    });
    let res: FetchLikeResponse;
    try {
      res = await getFetch()(`${base}/rpc`, { method: "POST", headers, body });
    } catch (e) {
      connected = false;
      publishHost();
      answer(call.request, {
        ok: false,
        error: { code: "offline", message: `server unreachable: ${e instanceof Error ? e.message : String(e)}`, retryable: true },
      });
      return;
    }
    if (res.status === 401 && !options.token) {
      // Stale cached standalone token; re-acquire once and retry.
      token = null;
      const fresh = await ensureSession();
      if (fresh) {
        try {
          res = await getFetch()(`${base}/rpc`, {
            method: "POST",
            headers: { ...headers, authorization: `Bearer ${fresh}` },
            body,
          });
        } catch (e) {
          answer(call.request, {
            ok: false,
            error: { code: "offline", message: `server unreachable: ${e instanceof Error ? e.message : String(e)}`, retryable: true },
          });
          return;
        }
      }
    }
    try {
      const bytes = new Uint8Array(await res.arrayBuffer());
      const decoded = decodeWire<ServerAnswer & { player?: string; name?: string }>(bytes);
      if (typeof decoded.player === "string") player = decoded.player;
      if (typeof decoded.name === "string") name = decoded.name;
      if (!connected) {
        connected = true;
        publishHost();
      }
      if (decoded && typeof decoded.ok === "boolean") {
        answer(call.request, decoded);
        return;
      }
      answer(call.request, {
        ok: false,
        error: { code: "failed", message: `malformed server response (HTTP ${res.status})`, retryable: res.status >= 500 },
      });
    } catch (e) {
      answer(call.request, {
        ok: false,
        error: { code: "failed", message: `failed to decode server response: ${e instanceof Error ? e.message : String(e)}`, retryable: false },
      });
    }
  }

  return {
    host: "http",
    get connected() {
      return connected;
    },
    get player() {
      return player;
    },
    get name() {
      return name;
    },
    attach(link) {
      linkRef = link;
      void ensureSession().then((tok) => {
        if (tok && options.notices !== false) connectWs();
      });
    },
    handle(calls, answer, link) {
      if (link) linkRef = link;
      for (const c of calls) {
        void dispatchCall(c, answer);
      }
    },
    close() {
      closed = true;
      if (reconnectTimer !== undefined) clearTimeout(reconnectTimer);
      reconnectTimer = undefined;
      try {
        ws?.close();
      } catch {
        /* ignore */
      }
      ws = null;
    },
  };
}
