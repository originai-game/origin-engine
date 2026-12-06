// One async transport policy for the web host and rayon pool Workers.
// Plain JS so the unbundled rayon pool imports this same code.
// Four asynchronous bodies stay below Stage's six per-thread streams, leaving
// room for browser-owned scripts or serial offline precaching.
// Zero synchronous XHR: all capability WASM modules load
// asynchronously during 4-track Parallel DAG Web Boot.
export const FETCH_CONCURRENCY = 4;
export const FETCH_DEADLINE_MS = 300_000;
const ATTEMPTS = 6;
let shared;
let active = 0;

export function fetchState(state) {
  if (state) shared = new Int32Array(state);
  else if (!shared && typeof SharedArrayBuffer === "function") shared = new Int32Array(new SharedArrayBuffer(4));
  return shared?.buffer;
}

function enter() {
  fetchState();
  if (!shared) {
    if (active >= FETCH_CONCURRENCY) return false;
    active++;
    return true;
  }
  const n = Atomics.load(shared, 0);
  return n < FETCH_CONCURRENCY && Atomics.compareExchange(shared, 0, n, n + 1) === n;
}

function leave() {
  if (shared) {
    Atomics.sub(shared, 0, 1);
    Atomics.notify(shared, 0);
  } else {
    active--;
  }
}

function delay(attempt, retryAfter) {
  const seconds = Number(retryAfter);
  const date = Date.parse(retryAfter);
  const asked = retryAfter === null ? 0 : Number.isFinite(seconds) ? seconds * 1000 : Number.isFinite(date) ? date - Date.now() : 0;
  return Math.max(Math.min(8000, 500 * 2 ** attempt), asked);
}

function retry(status) {
  return status === 0 || status === 429 || status === 503 || status >= 500;
}

function failure(url, status, attempt, cause) {
  return Object.assign(new Error(`cannot fetch ${url}: ${status ? `HTTP ${status}` : "network error"} after ${attempt + 1} attempt(s)${cause ? ` (${String(cause)})` : ""}`), { status });
}

function pause(ms, signal) {
  return new Promise((resolve, reject) => {
    signal.throwIfAborted();
    const abort = () => { clearTimeout(timer); reject(signal.reason); };
    const timer = setTimeout(() => { signal.removeEventListener("abort", abort); resolve(); }, ms);
    signal.addEventListener("abort", abort, { once: true });
  });
}

/** A complete body: the slot is not returned at headers, nor before a failed body's cancellation. */
export async function fetchResource(url, init = {}, progress) {
  const source = url instanceof Request ? url : String(url).replaceAll("#", "%23");
  url = source instanceof Request ? source.url : source;
  // Browser SRI can hide a 429's status and Retry-After behind TypeError.
  // Verify successful bytes here, before any consumer can see them.
  const { integrity = source instanceof Request ? source.integrity : undefined, ...options } = init;
  const deadline = AbortSignal.timeout(FETCH_DEADLINE_MS);
  const aborted = init.signal ?? (source instanceof Request ? source.signal : undefined);
  const signal = aborted ? AbortSignal.any([aborted, deadline]) : deadline;
  let status = 0;
  let cause;
  let attempt = 0;
  try {
    for (; attempt < ATTEMPTS; attempt++) {
      while (!enter()) await pause(10, signal);
      let response;
      let retryAfter = null;
      let invalidIntegrity = false;
      status = 0;
      try {
        signal.throwIfAborted();
        response = await fetch(source, { ...options, integrity: "", signal });
        status = response.status;
        if (response.ok) {
          const total = response.headers.has("content-encoding") ? 0 : Number(response.headers.get("content-length"));
          const chunks = [];
          let length = 0;
          if (response.body) {
            const reader = response.body.getReader();
            try {
              for (;;) {
                const { done, value } = await reader.read();
                if (done) break;
                chunks.push(value);
                length += value.length;
                progress?.(length, total);
              }
            } finally {
              await reader.cancel().catch(() => {});
              reader.releaseLock();
            }
          }
          const bytes = new Uint8Array(length);
          let offset = 0;
          for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.length; }
          if (integrity) {
            invalidIntegrity = true;
            const [algorithm] = integrity.split("-");
            const digest = new Uint8Array(await crypto.subtle.digest(algorithm.toUpperCase().replace("SHA", "SHA-"), bytes));
            let bin = "";
            for (const b of digest) bin += String.fromCharCode(b);
            if (`${algorithm}-${btoa(bin)}` !== integrity) throw new Error(`integrity: bytes do not match ${integrity}`);
            invalidIntegrity = false;
          }
          return new Response(status === 204 || status === 205 ? null : bytes, { status, statusText: response.statusText, headers: response.headers });
        }
        // Cross-origin asset bases must expose Retry-After through CORS.
        retryAfter = response.headers.get("retry-after");
        await response.body?.cancel();
        cause = undefined;
      } catch (e) {
        if (!invalidIntegrity) status = 0;
        cause = e;
        if (response?.body && !response.body.locked) await response.body.cancel().catch(() => {});
      } finally {
        leave();
      }
      progress?.(0, 0);
      if (!retry(status) || attempt === ATTEMPTS - 1) break;
      await pause(delay(attempt, retryAfter), signal);
    }
  } catch (e) { cause = e; }
  throw failure(url, status, Math.min(attempt, ATTEMPTS - 1), cause);
}

/**
 * Streaming variant of `fetchResource` for `WebAssembly.instantiateStreaming`:
 * passes the live response stream through a `TransformStream` to report progress
 * bytes without buffering the full body in memory first.
 */
export async function fetchResourceStream(url, init = {}, progress) {
  if (typeof TransformStream !== "function" || init.integrity) {
    return fetchResource(url, init, progress);
  }
  const source = typeof url === "string" || url instanceof URL ? String(url).replaceAll("#", "%23") : url;
  const deadline = Date.now() + FETCH_DEADLINE_MS;
  const { signal: outer, ...options } = init;
  let status = 0;
  let cause;
  let attempt = 0;
  try {
    for (; attempt < ATTEMPTS; attempt++) {
      const remaining = deadline - Date.now();
      if (remaining <= 0) throw failure(url, status, attempt, "deadline exceeded");
      const signal = outer ? AbortSignal.any([outer, AbortSignal.timeout(remaining)]) : AbortSignal.timeout(remaining);
      while (!enter()) await pause(10, signal);
      let retryAfter = null;
      let response;
      let handedOff = false;
      try {
        signal.throwIfAborted();
        response = await fetch(source, { ...options, signal });
        status = response.status;
        if (response.ok && response.body) {
          const total = response.headers.has("content-encoding") ? 0 : Number(response.headers.get("content-length"));
          let loaded = 0;
          let released = false;
          const release = () => {
            if (released) return;
            released = true;
            leave();
          };
          const ts = new TransformStream({
            transform(chunk, controller) {
              loaded += chunk.byteLength;
              progress?.(loaded, total);
              controller.enqueue(chunk);
            },
            flush() {
              release();
            },
          });
          const body = response.body.pipeThrough(ts);
          const wrapped = new ReadableStream({
            async start(controller) {
              const reader = body.getReader();
              try {
                for (;;) {
                  const { done, value } = await reader.read();
                  if (done) {
                    controller.close();
                    break;
                  }
                  controller.enqueue(value);
                }
              } catch (err) {
                controller.error(err);
              } finally {
                release();
              }
            },
            cancel(reason) {
              release();
              return body.cancel(reason).catch(() => {});
            },
          });
          const headers = new Headers(response.headers);
          if (!headers.get("content-type")?.includes("wasm")) {
            headers.set("content-type", "application/wasm");
          }
          handedOff = true;
          return new Response(wrapped, { status, statusText: response.statusText, headers });
        }
        if (response.ok) {
          return response;
        }
        retryAfter = response.headers.get("retry-after");
        await response.body?.cancel();
        cause = undefined;
      } catch (e) {
        status = 0;
        cause = e;
        if (response?.body && !response.body.locked) await response.body.cancel().catch(() => {});
      } finally {
        if (!handedOff) leave();
      }
      progress?.(0, 0);
      if (!retry(status) || attempt === ATTEMPTS - 1) break;
      await pause(delay(attempt, retryAfter), signal);
    }
  } catch (e) { cause = e; }
  throw failure(url, status, Math.min(attempt, ATTEMPTS - 1), cause);
}
