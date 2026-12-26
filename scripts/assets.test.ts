import { afterAll, afterEach, beforeEach, expect, test } from "bun:test";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

const bytes = "good";
const sha256 = createHash("sha256").update(bytes).digest("hex");
const address = `sha256/${sha256.slice(0, 2)}/${sha256}`;
const storePath = `/api/engine-assets/sha256/${sha256}`;
const requests: string[] = [];
const server = Bun.serve({
  hostname: "127.0.0.1", port: 0,
  fetch(request) {
    const path = new URL(request.url).pathname;
    requests.push(path);
    if (path === "/api/engine-assets/verify") return Response.json({ objects: [{ sha256, present: true, size: bytes.length, visibility: "public" }] });
    if (path === `/redirect/${address}`) return Response.redirect(new URL(storePath, request.url));
    if (path === `/corrupt/${address}`) return new Response("oops");
    if (path === `/mirror/${address}` || path === storePath) return new Response(bytes);
    return new Response(null, { status: 404 });
  },
});
afterAll(() => server.stop(true));

let root: string, target: string, cached: string;
beforeEach(() => {
  requests.length = 0;
  root = mkdtempSync(join(tmpdir(), "og-assets-"));
  target = join(root, "asset");
  cached = join(root, "cache", "blobs", address);
  writeFileSync(join(root, "og-assets.json"), JSON.stringify({
    files: [{ path: "asset", sha256, size: bytes.length, visibility: "public" }],
  }));
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

async function run(mode?: string, mirror?: string, command = "ensure", ...args: string[]) {
  const proc = Bun.spawn([process.execPath, join(import.meta.dir, "assets.ts"), command, root, ...args], {
    cwd: root, stdout: "ignore", stderr: "pipe",
    env: {
      ORIGIN_ENGINE_CACHE: join(root, "cache"), OG_ASSETS_URL: server.url.origin,
      OG_ASSETS_KEY: "test", OG_ASSETS_MODE: mode, OG_ASSETS_MIRROR: mirror,
    },
  });
  return { code: await proc.exited, error: await proc.stderr.text() };
}

test("offline validates directory mirror and cache, never requesting missing or corrupt pins", async () => {
  const mirror = join(root, "mirror");
  const blob = join(mirror, address);
  expect((await run("offline", mirror)).error).toContain("has none");
  mkdirSync(dirname(blob), { recursive: true });
  writeFileSync(blob, "oops");
  expect((await run("offline", mirror)).error).toContain("holds other bytes");
  expect(existsSync(target)).toBe(false);
  writeFileSync(blob, bytes);
  expect((await run("offline", mirror)).code).toBe(0);
  expect(readFileSync(cached, "utf8")).toBe(bytes);
  rmSync(target);
  expect((await run("offline")).code).toBe(0);
  expect(readFileSync(target, "utf8")).toBe(bytes);
  rmSync(target);
  writeFileSync(cached, "oops");
  expect((await run("offline")).error).toContain("cache holds other bytes");
  expect(existsSync(target)).toBe(false);
  expect(requests).toEqual([]);
});

test("offline rejects URL mirrors and invalid modes fail closed", async () => {
  const url = `${server.url.origin}/mirror`;
  expect((await run("offline", url)).error).toContain("OG_ASSETS_MIRROR");
  for (const mode of ["", "offlien"]) expect((await run(mode, url)).error).toContain("invalid OG_ASSETS_MODE");
  expect(requests).toEqual([]);
});

test("restricted modes block verify and push before any store request", async () => {
  writeFileSync(target, bytes);
  for (const mode of ["offline", "mirror"]) {
    for (const command of ["verify", "push"]) {
      const result = await run(mode, undefined, command);
      expect(result.code).toBe(1);
      expect(result.error).toContain(`OG_ASSETS_MODE=${mode}`);
    }
  }
  expect(requests).toEqual([]);
});

test("mirror uses only the explicit mirror, even on misses, bad bytes and redirects", async () => {
  expect((await run("mirror")).code).toBe(1);
  expect(requests).toEqual([]);
  for (const path of ["missing", "corrupt", "redirect", "mirror"]) {
    const result = await run("mirror", `${server.url.origin}/${path}`);
    expect(requests.splice(0)).toEqual([`/${path}/${address}`]);
    expect(result.code).toBe(path === "mirror" ? 0 : 1);
    expect(existsSync(target)).toBe(path === "mirror");
  }
  expect(readFileSync(target, "utf8")).toBe(bytes);
});

test("unset mode still falls back to the store", async () => {
  expect((await run(undefined, `${server.url.origin}/missing`)).code).toBe(0);
  expect(requests).toEqual([`/missing/${address}`, storePath]);
  expect(readFileSync(target, "utf8")).toBe(bytes);
});

test("a new pin says whether it is public, and a private one the store gives to everyone is refused", async () => {
  const visibility = () => JSON.parse(readFileSync(join(root, "og-assets.json"), "utf8")).files.map((f: { visibility: string }) => f.visibility);
  writeFileSync(join(root, "og-assets.json"), JSON.stringify({ files: [] }));
  writeFileSync(target, bytes);
  expect((await run(undefined, undefined, "pin", "asset")).error).toContain("--private");
  expect(visibility()).toEqual([]);
  expect((await run(undefined, undefined, "pin", "--private", "asset")).code).toBe(0);
  expect((await run(undefined, undefined, "pin", "asset")).code).toBe(0);
  expect(visibility()).toEqual(["private"]);
  for (const command of ["push", "verify"]) expect((await run(undefined, undefined, command)).error).toContain("open to everyone");
  expect((await run(undefined, undefined, "pin", "--public", "asset")).code).toBe(0);
  for (const command of ["push", "verify"]) expect((await run(undefined, undefined, command)).code).toBe(0);
});
