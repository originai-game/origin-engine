// Contract tests for `og serve` static dist/ hosting, backend-only flag refusal,
// and default db/secret resolution when `--dir` is omitted.
import { expect, test } from "bun:test";
import { existsSync, mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

declare const Bun: {
  spawn(
    cmd: string[],
    o: { cwd: string; env?: Record<string, string | undefined>; stdout: "pipe"; stderr: "pipe" },
  ): {
    stdout: ReadableStream<Uint8Array>;
    stderr: ReadableStream<Uint8Array>;
    kill(): void;
    exited: Promise<number>;
  };
  spawnSync(
    cmd: string[],
    o: { cwd: string; env?: Record<string, string | undefined>; stdout: "pipe"; stderr: "pipe" },
  ): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

const here = dirname(fileURLToPath(import.meta.url));
const serveScript = join(here, "..", "src", "node", "serve.ts");
const bunExe = process.argv[0] ?? "bun";

async function waitListening(stdout: ReadableStream<Uint8Array>): Promise<{
  event: string;
  url: string;
  port: number;
  server: boolean;
  auth: string;
}> {
  const reader = stdout.getReader();
  const dec = new TextDecoder();
  let buf = "";
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) throw new Error("serve.ts exited before emitting listening event");
      buf += dec.decode(value, { stream: true });
      let nl: number;
      while ((nl = buf.indexOf("\n")) >= 0) {
        const line = buf.slice(0, nl).trim();
        buf = buf.slice(nl + 1);
        if (!line) continue;
        const parsed = JSON.parse(line) as { event?: string; url?: string; port?: number; server?: boolean; auth?: string };
        if (parsed.event === "listening" && parsed.url) {
          return parsed as { event: string; url: string; port: number; server: boolean; auth: string };
        }
      }
    }
  } finally {
    reader.releaseLock();
  }
}

test("serve.ts serves static dist/ with COOP/COEP headers and rejects backend-only flags with exit 2", async () => {
  const dir = mkdtempSync(join(tmpdir(), "og-serve-static-"));
  try {
    const dist = join(dir, "dist");
    mkdirSync(dist, { recursive: true });
    writeFileSync(join(dist, "index.html"), "<!doctype html><title>Static Game</title>");
    writeFileSync(join(dist, "app.0123456789ab.js"), "console.log('ok');");

    // Backend-only flags must be rejected with exit code 2 when no server entry exists.
    for (const extra of [["--db", join(dir, "x.sqlite")], ["--auth", "hs256"], ["--dev"], ["--allow-data-loss"]]) {
      const rejected = Bun.spawnSync([bunExe, serveScript, "--dir", dist, "--port", "0", ...extra], {
        cwd: dir,
        stdout: "pipe",
        stderr: "pipe",
      });
      expect(rejected.exitCode, new TextDecoder().decode(rejected.stderr)).toBe(2);
    }

    // Valid static serve emits listening JSON with server:false, auth:"none" and serves files.
    const proc = Bun.spawn([bunExe, serveScript, "--dir", dist, "--port", "0", "--host", "127.0.0.1", "--json"], {
      cwd: dir,
      stdout: "pipe",
      stderr: "pipe",
    });
    try {
      const info = await waitListening(proc.stdout);
      expect(info.event).toBe("listening");
      expect(info.server).toBe(false);
      expect(info.auth).toBe("none");
      expect(info.port).toBeGreaterThan(0);

      const indexRes = await fetch(info.url);
      expect(indexRes.status).toBe(200);
      expect(await indexRes.text()).toContain("Static Game");
      expect(indexRes.headers.get("cross-origin-opener-policy")).toBe("same-origin");
      expect(indexRes.headers.get("cross-origin-embedder-policy")).toBe("require-corp");
      expect(indexRes.headers.get("cross-origin-resource-policy")).toBe("same-origin");
      expect(indexRes.headers.get("cache-control")).toBe("no-cache");

      const assetRes = await fetch(`${info.url}app.0123456789ab.js`);
      expect(assetRes.status).toBe(200);
      expect(assetRes.headers.get("cache-control")).toBe("public, max-age=31536000, immutable");
    } finally {
      proc.kill();
      await proc.exited;
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("serve.ts resolves default db and secret in cwd when --dir is omitted and dist/ does not exist", async () => {
  const dir = mkdtempSync(join(tmpdir(), "og-serve-nodir-"));
  try {
    const serverFile = join(dir, "server.ts");
    const schemaImport = join(here, "..", "src", "schema.ts");
    const serverImport = join(here, "..", "src", "server", "index.ts");
    writeFileSync(
      serverFile,
      `import { defineContract, query, s } from ${JSON.stringify(schemaImport)};
import { defineServer } from ${JSON.stringify(serverImport)};
const contract = defineContract({
  queries: { ping: query({ input: {}, output: { pong: s.bool() } }) },
  mutations: {},
  actions: {},
  notices: {},
});
export default defineServer({
  contract,
  queries: { ping: () => ({ pong: true }) },
});
`,
    );

    const proc = Bun.spawn([bunExe, serveScript, "--server", serverFile, "--port", "0", "--host", "127.0.0.1", "--json"], {
      cwd: dir,
      stdout: "pipe",
      stderr: "pipe",
    });
    try {
      const info = await waitListening(proc.stdout);
      expect(info.server).toBe(true);
      expect(info.auth).toBe("standalone");
      const health = (await (await fetch(`${info.url.replace(/\/$/, "")}/_server/health`)).json()) as { ok: boolean; queries: string[] };
      expect(health.ok).toBe(true);
      expect(health.queries).toEqual(["ping"]);
      expect(existsSync(join(dir, "server.sqlite"))).toBe(true);
      expect(existsSync(join(dir, "server.secret"))).toBe(true);
      expect(existsSync(join(dir, "dist"))).toBe(false);
    } finally {
      proc.kill();
      await proc.exited;
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
