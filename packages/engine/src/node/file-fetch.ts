// Node's fetch does not read file URLs. Keep every other transport (and
// integrity checking for network resources) on the host's own fetch.
import { readFileSync } from "node:fs";

/** Installs a `file:` URL handler on `globalThis.fetch` and returns a restore callback. */
export function installFileFetch(): () => void {
  const savedFetch = globalThis.fetch;
  globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = input instanceof Request ? input.url : String(input);
    if (!url.startsWith("file:")) return savedFetch(input, init);
    try {
      return new Response(new Uint8Array(readFileSync(new URL(url))), {
        headers: { "content-type": url.endsWith(".wasm") ? "application/wasm" : "application/octet-stream" },
      });
    } catch {
      return new Response(null, { status: 404 });
    }
  }) as typeof globalThis.fetch;
  return () => {
    globalThis.fetch = savedFetch;
  };
}
