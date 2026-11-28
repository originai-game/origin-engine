// Drives the exact Worker bundle emitted by og build, without a browser or
// GPU. Only the Worker's message port and file transport are supplied here;
// boot, game registration, wasm binding, input and ticks stay in that bundle.
// Run in a fresh process: the engine binding and Worker scope are process-wide.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import type { Start, Message } from "../web/worker/messages.ts";
import { noPlatform, type PlatformCall } from "../platform-local.ts";

export interface WebReplay {
  readonly bundle: string;
  readonly start: Omit<Start, "type" | "canvas" | "autoplay" | "prime" | "lanes" | "ring" | "rpc">;
  readonly ticks: number;
  readonly inputs?: readonly { readonly tick: number; readonly event: Extract<Message, { type: "input" }>["event"] }[];
}

/** A scripted replay through the web Worker's public message protocol. */
export async function replayWeb(replay: WebReplay): Promise<{ host: "web"; jsEngine: "JavaScriptCore" | "V8"; hashes: string[] }> {
  if (!Number.isSafeInteger(replay.ticks) || replay.ticks < 0) throw new Error("ticks must be a nonnegative integer");
  for (const input of replay.inputs ?? []) {
    if (!Number.isSafeInteger(input.tick) || input.tick < 0 || input.tick >= replay.ticks) throw new Error("input tick must be inside the replay");
  }
  const savedFetch = globalThis.fetch;
  const scope = {
    onmessage: null as ((event: { data: Message }) => unknown) | null,
    postMessage(message: unknown) {
      const m = message as { type: string; id?: number; value?: unknown; error?: unknown; message?: string; calls?: PlatformCall[] };
      if (m.type === "error" || m.type === "crash") throw new Error(m.message ?? JSON.stringify(m.error));
      if (m.type === "platform") noPlatform.handle(m.calls!, (request, answer) => {
        void scope.onmessage!({ data: { type: "platform-answer", request, answer } });
      });
      if (m.type === "result") {
        if (m.error) throw new Error(String(m.error));
        answer = m.value;
      }
      if (m.type === "ready") ready = true;
    },
  };
  let answer: unknown;
  let ready = false;
  // Node's fetch does not read file URLs. Keep every other transport (and
  // integrity checking for network resources) on the host's own fetch.
  globalThis.fetch = async (input, init) => {
    const url = input instanceof Request ? input.url : String(input);
    if (!url.startsWith("file:")) return savedFetch(input, init);
    try {
      return new Response(new Uint8Array(readFileSync(new URL(url))), { headers: { "content-type": url.endsWith(".wasm") ? "application/wasm" : "application/octet-stream" } });
    } catch {
      return new Response(null, { status: 404 });
    }
  };
  Object.defineProperty(globalThis, "self", { value: scope, configurable: true });
  try {
    await import(pathToFileURL(resolve(replay.bundle)).href);
    if (!scope.onmessage) throw new Error("bundle did not install the engine Worker");
    const send = async (data: Message) => { await scope.onmessage!({ data }); };
    await send({ ...replay.start, type: "start", autoplay: false, prime: false });
    if (!ready) throw new Error("web Worker did not become ready");
    const call = async (method: string, args: unknown[] = []) => {
      answer = undefined;
      await send({ type: "call", id: 1, method, args });
      return answer;
    };
    const hashes = [String(await call("hash"))];
    for (let tick = 0; tick < replay.ticks; tick++) {
      for (const input of replay.inputs ?? []) if (input.tick === tick) await send({ type: "input", event: input.event });
      const deadline = performance.now() + 30_000;
      for (;;) {
        const advanced = await call("advance", [1]) as { ok: boolean; value: number; reason?: string };
        if (!advanced.ok) throw new Error(advanced.reason);
        if (advanced.value === tick + 1) break;
        if (performance.now() >= deadline) throw new Error(`web replay stalled before tick ${tick + 1}`);
        // Async content can hold advance at the same tick. Yield for its
        // fetch to finish; never count a loading attempt as a simulation tick.
        await new Promise((done) => setTimeout(done, 0));
      }
      hashes.push(String(await call("hash")));
    }
    return { host: "web", jsEngine: "Bun" in globalThis ? "JavaScriptCore" : "V8", hashes };
  } finally {
    globalThis.fetch = savedFetch;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    const replay = JSON.parse(readFileSync(process.argv[2]!, "utf8")) as WebReplay;
    console.log(JSON.stringify(await replayWeb(replay)));
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
