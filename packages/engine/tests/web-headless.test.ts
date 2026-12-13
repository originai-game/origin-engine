// Contract tests for shared file:// fetch adapter, web-headless worker tick-rate
// handling, web-test default locale handling, and explore --host web wiring.
import { expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { installFileFetch } from "../src/node/file-fetch.ts";
import { replayWeb } from "../src/node/web-headless.ts";
import { PLAYTEST_CLOCK } from "../src/playtest.ts";

const here = dirname(fileURLToPath(import.meta.url));

test("installFileFetch serves file: URLs, delegates others, and restores globalThis.fetch", async () => {
  const dir = mkdtempSync(join(tmpdir(), "og-file-fetch-"));
  const before = globalThis.fetch;
  try {
    const wasmFile = join(dir, "sample.wasm");
    const binFile = join(dir, "sample.ogb");
    writeFileSync(wasmFile, new Uint8Array([0x00, 0x61, 0x73, 0x6d]));
    writeFileSync(binFile, new Uint8Array([1, 2, 3]));

    const restore = installFileFetch();
    try {
      const wasmRes = await fetch(pathToFileURL(wasmFile).href);
      expect(wasmRes.status).toBe(200);
      expect(wasmRes.headers.get("content-type")).toBe("application/wasm");
      expect(new Uint8Array(await wasmRes.arrayBuffer())).toEqual(new Uint8Array([0x00, 0x61, 0x73, 0x6d]));

      const binRes = await fetch(pathToFileURL(binFile).href);
      expect(binRes.status).toBe(200);
      expect(binRes.headers.get("content-type")).toBe("application/octet-stream");
      expect(new Uint8Array(await binRes.arrayBuffer())).toEqual(new Uint8Array([1, 2, 3]));

      const missingRes = await fetch(pathToFileURL(join(dir, "missing.ogb")).href);
      expect(missingRes.status).toBe(404);
    } finally {
      restore();
    }
    expect(globalThis.fetch).toBe(before);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("replayWeb supplies the playtest clock and requires the worker's simulation rate", async () => {
  const dir = mkdtempSync(join(tmpdir(), "og-web-headless-"));
  try {
    const makeMockWorker = (name: string, readyPayload: string) => {
      const file = join(dir, name);
      writeFileSync(
        file,
        `let tick = 0;
self.onmessage = async ({ data }) => {
  if (data.type === "start") {
    if (data.clock !== ${PLAYTEST_CLOCK}) throw new Error("missing playtest clock at startup");
    self.postMessage(${readyPayload});
    return;
  }
  if (data.type === "call") {
    if (data.method === "hash") {
      self.postMessage({ type: "result", id: data.id, value: "hash-" + tick });
      return;
    }
    if (data.method === "advance") {
      tick += data.args[0];
      self.postMessage({ type: "result", id: data.id, value: { ok: true, value: tick } });
      return;
    }
  }
  if (data.type === "stop") return;
};
`,
      );
      return file;
    };

    // Valid worker reporting ready: { type: "ready", rate: 120 } without project.tick.
    const goodBundle = makeMockWorker("worker-good.mjs", `{ type: "ready", rate: 120 }`);
    const result = await replayWeb({
      bundle: goodBundle,
      ticks: 2,
      start: { glue: "file:///unused.js", wasm: "file:///unused.wasm" },
    });
    expect(result.host).toBe("web");
    expect(result.hashes).toEqual(["hash-0", "hash-1", "hash-2"]);

    // Worker omitting rate must be rejected (no project.tick ?? 60 fallback shim).
    const badBundle = makeMockWorker("worker-missing-rate.mjs", `{ type: "ready" }`);
    await expect(
      replayWeb({
        bundle: badBundle,
        ticks: 1,
        start: { glue: "file:///unused.js", wasm: "file:///unused.wasm", project: { tick: 60 } },
      }),
    ).rejects.toThrow(/tick rate/i);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("web-test.ts does not hardcode locale: 'en' and explore.ts wires web preload/fetcher/prepare", () => {
  const webTestSrc = readFileSync(join(here, "../src/node/web-test.ts"), "utf8");
  expect(webTestSrc).not.toContain('locale: "en"');

  const exploreSrc = readFileSync(join(here, "../src/node/explore.ts"), "utf8");
  for (const symbol of [
    "installFileFetch",
    "installInflater",
    "installTranscoder",
    "preloadBundle",
    "installFetcher",
    "deferStart: true",
    "engine.prepare()",
    "setTimeout(done, 0)",
  ]) {
    expect(exploreSrc).toContain(symbol);
  }
});
