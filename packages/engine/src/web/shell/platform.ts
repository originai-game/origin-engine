// og.platform and the rooms on the page (shell.ts): what answers the
// engine's platform calls (the browser's own storage by default, a Player
// bridge for instance) and what carries its rooms.

import { localPlatform, storagePersistence, type PlatformAnswer, type PlatformCall, type PlatformHost, type PlatformLink, type PlatformNotice } from "../../platform-local.ts";
import { noServer, type ServerAnswer, type ServerCall, type ServerHost, type ServerLink, type ServerNoticePayload } from "../../server-host.ts";
import { withServerMind } from "../../server-mind.ts";
import type { RoomProvider, SessionProvider } from "../../provider.ts";
import type { RoomHostEvent, RoomHostOp } from "../../../types/internal.d.ts";

/**
 * What carries og.platform's rooms on the web: the engine's room ops
 * (`{ op: "create" | "join" | "quick" | "leave" | "send", ... }`, og-net's protocol) in, its room events
 * (`joined`, `peer_joined`, `peer_left`, `message`, `left`, `error`) out, in order. The provider
 * contract's RoomProvider (`@origingame/engine/provider`).
 */
export type RoomHost = RoomProvider;

export class PlatformBridge {
  /** A message to the engine Worker. */
  readonly #post: (message: Record<string, unknown>) => void;
  #rooms: RoomHost | null = null;
  #sessions: SessionProvider | null = null;
  /** What the page set to answer og.platform; `#platform` is it with the server's mind, when it has one. */
  #given: PlatformHost = localPlatform(storagePersistence(`og.platform:${globalThis.location?.pathname ?? "/"}`));
  #platform: PlatformHost = this.#given;
  #server: ServerHost = noServer;
  #pause: (on: boolean) => void;
  #tick: number | null = null;
  #pauseTimer: ReturnType<typeof setInterval> | undefined;

  /** `tick` is the tick the Worker last reached; `play` starts or stops the clock, the default pause. */
  constructor(post: (message: Record<string, unknown>) => void, tick: () => number | null, play: (on: boolean) => void) {
    this.#post = post;
    this.#pause = (on) => play(!on);
    const bridge = this;
    this.#link = {
      get tick() {
        return bridge.#tick ?? tick() ?? 0;
      },
      answer: (request: number, answer: PlatformAnswer) => post({ type: "platform-answer", request, answer }),
      notify: (notice: PlatformNotice) => bridge.notify(notice),
      pause: () => {
        bridge.#startPauseTimer();
        bridge.#pause(true);
      },
      resume: () => {
        bridge.#clearPauseTimer();
        bridge.#pause(false);
      },
    };
    this.#serverLink = {
      get tick() {
        return bridge.#tick ?? tick() ?? 0;
      },
      answer: (request: number, answer: ServerAnswer) => post({ type: "server-answer", request, answer }),
      notify: (notice: ServerNoticePayload) => post({ type: "server-notice", notice }),
      setHost: (info) => {
        post({ type: "server-host", ...info, poll: typeof bridge.#server.poll === "function" });
        bridge.#mind();
      },
    };
  }

  #startPauseTimer(): void {
    if (this.#pauseTimer !== undefined) return;
    this.#pauseTimer = setInterval(() => {
      this.#platform.poll?.(this.#link);
    }, 16);
  }

  #clearPauseTimer(): void {
    if (this.#pauseTimer === undefined) return;
    clearInterval(this.#pauseTimer);
    this.#pauseTimer = undefined;
  }

  /** What the platform host may do besides answering: notices, and pausing the game while an ad shows (onPlatformPause). */
  readonly #link: PlatformLink;
  readonly #serverLink: ServerLink;

  /** What answers og.platform's calls now. */
  get platform(): PlatformHost {
    return this.#platform;
  }

  /** Shell.setRooms. */
  setRooms(host: RoomHost | null, link?: string): void {
    this.#rooms = host;
    this.#post({ type: "room-host", host: host ? host.host : "none", ...(link ? { join: link } : {}) });
    // After the engine knows its host: what the provider heard already (a room joined at connect) follows.
    host?.attach?.(this.#deliverRooms);
  }

  /** Shell.setSessions. */
  setSessions(provider: SessionProvider | null): void {
    this.#sessions = provider;
    this.#post({ type: "shared-host", host: provider ? provider.host : "none" });
  }

  /** Shell.setServer. */
  setServer(host: ServerHost | null): void {
    const next = host ?? noServer;
    if (this.#server !== next) this.#server.close?.();
    this.#server = next;
    this.#post({
      type: "server-host",
      host: next.host,
      connected: next.connected,
      player: next.player ?? "",
      name: next.name ?? "",
      poll: typeof next.poll === "function",
    });
    next.attach?.(this.#serverLink);
    this.#mind();
  }

  /** The game's server answers `mind.complete` where the platform does not: the engine hears when that changes. */
  #mind(): void {
    const next = withServerMind(this.#given, this.#server);
    if (next.capabilities.length !== this.#platform.capabilities.length) this.#attach(next);
  }

  /** The Worker's ask (a `shared` message) for a connection to a world, answered by the session provider. */
  session(request: number, world: string, reconnect: boolean): void {
    const answer = (grant: Record<string, unknown>) => this.#post({ type: "shared-session", request, grant });
    const provider = this.#sessions;
    if (!provider) return answer({ ok: false, code: "none", message: "this page has no session provider" });
    provider.connect({ world, reconnect }).then(
      (a) =>
        answer(
          a.ok
            ? { ok: true, url: a.url, ...(a.token !== undefined ? { token: a.token } : {}), ...(a.webtransport !== undefined ? { webtransport: a.webtransport } : {}) }
            : { ok: false, code: a.error.code, message: a.error.message },
        ),
      (e: unknown) => answer({ ok: false, code: "failed", message: `the session provider threw: ${e instanceof Error ? e.message : String(e)}` }),
    );
  }

  /** Room events to the engine, in order (og_room_deliver). */
  readonly #deliverRooms = (events: RoomHostEvent[]): void => this.#post({ type: "room-events", events });

  /** The engine's room ops (a `room` message), to the room host. */
  rooms(ops: RoomHostOp[]): void {
    const deliver = this.#deliverRooms;
    if (this.#rooms) this.#rooms.handle(ops, deliver);
    // No room host: what asked for a room hears so (the engine refuses first while its host is none).
    else deliver(ops.filter((o) => o["op"] === "create" || o["op"] === "join" || o["op"] === "quick").map((o) => ({ type: "error", op: o["op"], code: "unavailable", message: "this page carries no rooms" })));
  }

  /** The engine's platform calls (a `platform` message), to the host. */
  calls(calls: PlatformCall[]): void {
    if (calls.length > 0) this.#tick = calls[calls.length - 1]!.tick;
    this.#platform.handle(calls, this.#link.answer, this.#link);
    this.#platform.poll?.(this.#link);
  }

  /** The engine's server calls (a `server` message), to the attached ServerHost. */
  serverCalls(calls: ServerCall[]): void {
    if (calls.length > 0) this.#tick = calls[calls.length - 1]!.tick;
    this.#server.handle(calls, this.#serverLink.answer, this.#serverLink);
    this.#server.poll?.(this.#serverLink);
  }

  /** The Worker pumped og.platform: ask a polling host at the Worker's current tick. */
  pollPlatform(tick?: number): void {
    if (typeof tick === "number") this.#tick = tick;
    this.#platform.poll?.(this.#link);
  }

  /** The Worker pumped og.server: ask a polling server host at the Worker's current tick. */
  pollServer(tick?: number): void {
    if (typeof tick === "number") this.#tick = tick;
    this.#server.poll?.(this.#serverLink);
  }

  /** Shell.onPlatformPause. */
  onPause(pause: (on: boolean) => void): void {
    this.#pause = pause;
  }

  /** Shell.notify. */
  notify(notice: PlatformNotice): void {
    this.#post({ type: "platform-notice", notice });
  }

  /** Shell.setPlatform. */
  setPlatform(host: PlatformHost): void {
    this.#clearPauseTimer();
    this.#given = host;
    this.#attach(withServerMind(host, this.#server));
  }

  #attach(host: PlatformHost): void {
    this.#platform = host;
    this.#post({ type: "platform-host", host: host.host, capabilities: host.capabilities, time: host.time, poll: typeof host.poll === "function" });
  }

  /** Close any active server host transport and pause timer on shell disposal. */
  dispose(): void {
    this.#clearPauseTimer();
    this.#server.close?.();
  }
}
