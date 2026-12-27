// The Web boot's delivery DAG: shared dependencies arrive once, unrelated
// regions stay lazy, and conflicting/cyclic manifests cannot start a game.
import { expect, test } from "bun:test";
import { encodeBundleManifest, MANIFEST_FILE } from "../src/bundle-manifest.ts";
import { installFetcher, preloadBundle } from "../src/web/boot.ts";
import type { WebExtras } from "../src/web/host.ts";
import { downloadsOf, serviceWorkerLists } from "../src/node/web-build.ts";

declare const Bun: {
  serve(options: { port: number; fetch(request: Request): Response | Promise<Response> }): { port: number; stop(force: boolean): void };
  build(options: { entrypoints: string[]; target: string; format: string }): Promise<{ outputs: Array<{ text(): Promise<string> }> }>;
};

test("delivery boot follows pinned dependencies without fetching other regions", async () => {
  const digest = async (bytes: Uint8Array | string) => {
    const raw = typeof bytes === "string" ? new TextEncoder().encode(bytes) : bytes;
    return `sha384-${btoa(String.fromCharCode(...new Uint8Array(await crypto.subtle.digest("SHA-384", new Uint8Array(raw)))))}`;
  };
  const sharedPayload = new TextEncoder().encode("shared payload");
  const shared = encodeBundleManifest({
    outputs: [{ id: "shared", file: "shared.ogb", type: "og.Scene", integrity: await digest(sharedPayload) }],
  });
  const sharedDigest = await digest(shared);
  const dependency = { file: `delivery/shared/${MANIFEST_FILE}`, integrity: sharedDigest };
  const other = encodeBundleManifest({
    requires: [{ file: `../shared/${MANIFEST_FILE}`, integrity: sharedDigest }],
    outputs: [{ id: "other", file: "other.ogb", type: "og.Scene", group: "other/cells" }],
  });
  const base = encodeBundleManifest({
    requires: [dependency, { file: `delivery/other/${MANIFEST_FILE}`, integrity: await digest(other) }],
    outputs: [{ id: "boot", file: "boot.ogb", type: "og.Scene", integrity: await digest("boot payload") }],
  });
  const files = new Map<string, Uint8Array<ArrayBuffer> | string>([
    [`/cooked/${MANIFEST_FILE}`, base],
    ["/cooked/boot.ogb", "boot payload"],
    [`/cooked/delivery/shared/${MANIFEST_FILE}`, shared],
    ["/cooked/delivery/shared/shared.ogb", sharedPayload],
    [`/cooked/delivery/other/${MANIFEST_FILE}`, other],
  ]);
  const requests: string[] = [];
  const server = Bun.serve({ port: 0, fetch(req) {
    const path = new URL(req.url).pathname;
    requests.push(path);
    const file = files.get(path);
    return new Response(file ?? "missing", { status: file === undefined ? 404 : 200 });
  } });
  try {
    const puts = new Map<string, string>();
    const failures: string[] = [];
    const glue = {
      og_web_put_file: (path: string, bytes: Uint8Array) => { puts.set(new URL(path).pathname, new TextDecoder().decode(bytes)); },
      og_web_fail_file: (_path: string, reason: string) => { failures.push(reason); },
    };
    const root = `http://localhost:${server.port}`;
    const loaded = await preloadBundle(glue, root, () => {});
    expect(failures).toEqual([]);
    expect(loaded).toMatchObject({ files: 2, failed: 0, streamed: 1 });
    expect(puts.get("/cooked/delivery/shared/shared.ogb")).toBe("shared payload");
    expect(requests.filter((p) => p.endsWith(`shared/${MANIFEST_FILE}`))).toHaveLength(1);
    expect(requests.some((p) => p.includes("other.ogb") || p.includes("expansion"))).toBeFalse();
    files.set(`/cooked/${MANIFEST_FILE}`, encodeBundleManifest({
      requires: [dependency, { ...dependency, integrity: await digest("wrong version") }],
    }));
    await expect(preloadBundle(glue, root, () => {})).rejects.toThrow("conflicting delivery manifest pins");
    files.set(`/cooked/${MANIFEST_FILE}`, encodeBundleManifest({
      requires: [{ file: `./${MANIFEST_FILE}` }],
    }));
    await expect(preloadBundle(glue, root, () => {})).rejects.toThrow("delivery dependency cycle");
    const sizes = downloadsOf([
      { path: "cooked/base.ogb", bytes: 13, compressed: 7, codec: "brotli-5" },
      { path: `cooked/delivery/north/${MANIFEST_FILE}`, bytes: 19, compressed: 11, codec: "brotli-5" },
      { path: "cooked/delivery/north/stream/north/cells.ogb", bytes: 23, compressed: 17, codec: "brotli-5" },
    ], new Set(), new Set(), new Set([`cooked/delivery/north/${MANIFEST_FILE}`, "cooked/delivery/north/stream/north/cells.ogb"]));
    expect(sizes.later.packs).toEqual({ files: 2, bytes: 42, compressed: 28 });
    expect(sizes.boot.single.cooked).toEqual({ files: 1, bytes: 13, compressed: 7 });
  } finally {
    server.stop(true);
  }
});

test("web boot and lazy fonts share body slots and recover Retry-After refusals", async () => {
  const boot = Array.from({ length: 12 }, (_, i) => ({ id: `asset${i}`, file: `asset${i}.ogb`, type: "og.Scene" }));
  const face = "required.ttf.face.ogb";
  const manifest = encodeBundleManifest({
    // The default UI's icons, which no code names here: not a boot file.
    outputs: [...boot, { id: "required", file: face, type: "og.Font" }, { id: "icons", file: "icons.ts.later.ogb", type: "og.Font" }],
    preload: [face],
  });
  const seen = new Map<string, number[]>();
  let active = 0, peak = 0, overflow = 0;
  const server = Bun.serve({ port: 0, fetch(req) {
    const path = new URL(req.url).pathname;
    const times = seen.get(path) ?? [];
    times.push(Date.now());
    seen.set(path, times);
    if (path.endsWith(MANIFEST_FILE)) return new Response(manifest);
    if (active >= 6) {
      overflow++;
      return new Response("busy", { status: 429, headers: { "retry-after": "1" } });
    }
    if (times.length === 1 && (path.endsWith(face) || path.includes("lazy"))) {
      return new Response("busy", { status: path.endsWith(face) ? 429 : 503, headers: { "retry-after": "1" } });
    }
    active++;
    peak = Math.max(peak, active);
    // Headers and the first byte arrive immediately; the slot lives until
    // the rest of the body, not merely until fetch() resolves.
    const bytes = new TextEncoder().encode(`payload:${path}`);
    return new Response(new ReadableStream<Uint8Array>({
      async start(controller) {
        controller.enqueue(bytes.slice(0, 1));
        await new Promise((r) => setTimeout(r, 40));
        controller.enqueue(bytes.slice(1));
        controller.close();
        active--;
      },
    }), { headers: { "content-length": String(bytes.length) } });
  } });
  try {
    const root = `http://localhost:${server.port}`;
    const puts = new Map<string, string>();
    const failures: string[] = [];
    let ask!: (path: string) => void;
    let arrived!: () => void;
    const lazy = new Promise<void>((r) => { arrived = r; });
    const glue = {
      og_web_set_fetcher: (fetch: (path: string) => void) => { ask = fetch; },
      og_web_put_file: (path: string, bytes: Uint8Array) => {
        puts.set(new URL(path).pathname, new TextDecoder().decode(bytes));
        if (puts.has("/cooked/lazy0.face.ogb") && puts.has("/cooked/lazy1.face.ogb")) arrived();
      },
      og_web_fail_file: (_path: string, reason: string) => { failures.push(reason); arrived(); },
    } as unknown as WebExtras;
    installFetcher(glue);
    const loading = preloadBundle(glue, root, () => {});
    for (let i = 0; i < 2; i++) ask(`${root}/cooked/lazy${i}.face.ogb`);
    const [loaded] = await Promise.all([loading, lazy]);
    expect(failures).toEqual([]);
    expect(loaded).toMatchObject({ files: 13, failed: 0 });
    for (const file of [...boot.map((f) => f.file), face, "lazy0.face.ogb", "lazy1.face.ogb"]) {
      expect(puts.get(`/cooked/${file}`)).toBe(`payload:/cooked/${file}`);
    }
    expect(overflow).toBe(0);
    expect(peak).toBeLessThanOrEqual(6);
    for (const file of [face, "lazy0.face.ogb", "lazy1.face.ogb"]) {
      const times = seen.get(`/cooked/${file}`)!;
      expect(times).toHaveLength(2);
      expect(times[1]! - times[0]!).toBeGreaterThanOrEqual(1000);
    }
  } finally {
    server.stop(true);
  }
}, 15_000);

test("a font face passes the default UI's pictures still on their way", async () => {
  let open = () => {};
  const held = new Promise<void>((resolve) => { open = resolve; });
  const server = Bun.serve({ port: 0, fetch: async (req) => {
    if (req.url.endsWith(".later.ogb")) await held;
    return new Response("bytes");
  } });
  try {
    const got: string[] = [];
    let ask!: (path: string) => void;
    let face = () => {}, all = () => {};
    const faceIn = new Promise<void>((resolve) => { face = resolve; });
    const allIn = new Promise<void>((resolve) => { all = resolve; });
    const glue = {
      og_web_set_fetcher: (fetch: (path: string) => void) => { ask = fetch; },
      og_web_put_file: (path: string) => { got.push(path); if (path.includes("face")) face(); },
      og_web_fail_file: (path: string, why: string) => { throw new Error(`${path}: ${why}`); },
    } as unknown as WebExtras;
    installFetcher(glue, null, {}, () => all());
    const root = `http://localhost:${server.port}/cooked/`;
    for (let i = 0; i < 9; i++) ask(`${root}icon${i}.later.ogb`);
    ask(`${root}sans.face.ogb`);
    await faceIn;
    expect(got).toEqual([`${root}sans.face.ogb`]);
    open();
    await allIn;
    expect(got.length).toBe(10);
  } finally {
    server.stop(true);
  }
});

test("offline play keeps the default UI's pictures, and installs without one", () => {
  const lists = serviceWorkerLists(["game.js", "cooked/a.ogb", "cooked/check.svg.later.ogb", "cooked/sans.face.ogb", "cooked/coin.svg.later.ogb"], new Set(), new Set(["cooked/coin.svg.later.ogb"]));
  expect(lists).toEqual({ files: ["./", "game.js", "cooked/a.ogb", "cooked/coin.svg.later.ogb"], lazy: ["cooked/sans.face.ogb"], optional: ["cooked/check.svg.later.ogb"], single: [], lanes: [] });
});

test("the service worker keeps what the page used, and installs without a capability module, never without an engine file", async () => {
  const built = await Bun.build({ entrypoints: [new URL("../shell/sw.ts", import.meta.url).pathname], target: "browser", format: "iife" });
  const code = await built.outputs[0]!.text();
  /** Installs a build whose files are `lists` where the server has only `served`; what it then answers for `asked`. */
  const install = async (lists: Record<string, unknown>, served: Set<string>, asked: string, used: string[] = []) => {
    const server = Bun.serve({ port: 0, fetch: (req) => {
      const path = new URL(req.url).pathname;
      return served.has(path) ? new Response(path) : new Response("missing", { status: 404 });
    } });
    const root = `http://localhost:${server.port}/`;
    const kept = new Map<string, Response>();
    const cache = {
      put: async (url: string, r: Response) => void kept.set(new URL(url, root).href, r),
      match: async (url: string) => kept.get(new URL(url, root).href)?.clone(),
    };
    const on = new Map<string, (e: Record<string, unknown>) => void>();
    const worker = {
      registration: { scope: root },
      clients: { claim: async () => {} },
      skipWaiting: async () => {},
      addEventListener: (type: string, fn: (e: Record<string, unknown>) => void) => on.set(type, fn),
    };
    try {
      let done: Promise<unknown> = Promise.resolve();
      new Function("OG_SW", "globalThis", "caches", code)({ version: "1", ...lists }, worker, { open: async () => cache, keys: async () => [] });
      on.get("install")!({ waitUntil: (p: Promise<unknown>) => { done = p; } });
      await done;
      on.get("message")!({ data: { type: "og-cache", files: used.map((f) => root + f) }, waitUntil: (p: Promise<unknown>) => { done = p; } });
      await done;
      const cached = [...kept.keys()].map((u) => new URL(u).pathname);
      let answer: Promise<Response> | undefined;
      on.get("fetch")!({ request: new Request(new URL(asked, root)), respondWith: (r: Promise<Response>) => { answer = r; } });
      return { cached, status: (await answer)?.status };
    } finally {
      server.stop(true);
    }
  };
  const lists = { files: ["game.js"], single: ["engine.wasm"], optional: ["cap.wasm"], hashes: {} };
  const all = await install(lists, new Set(["/game.js", "/engine.wasm", "/cap.wasm"]), "cap.wasm");
  expect(all).toEqual({ cached: ["/game.js", "/engine.wasm", "/cap.wasm", "/og-sw-index.json"], status: 200 });
  const without = await install(lists, new Set(["/game.js", "/engine.wasm"]), "cap.wasm");
  expect(without).toEqual({ cached: ["/game.js", "/engine.wasm", "/og-sw-index.json"], status: 404 });
  // A font the page fetched before the worker was there, and a file that is not the build's.
  const visited = await install({ ...lists, lazy: ["sans.face.ogb", "serif.face.ogb"] }, new Set(["/game.js", "/engine.wasm", "/cap.wasm", "/sans.face.ogb", "/other"]), "sans.face.ogb", ["sans.face.ogb", "other"]);
  expect(visited).toEqual({ cached: ["/game.js", "/engine.wasm", "/cap.wasm", "/og-sw-index.json", "/sans.face.ogb"], status: 200 });
  await expect(install(lists, new Set(["/game.js", "/cap.wasm"]), "game.js")).rejects.toThrow("engine.wasm");
});
