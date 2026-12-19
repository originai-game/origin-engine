// The catalogue contract: `catalog` writes the entries the platform's Origin
// Assets catalogue takes, and `register` sends exactly those, only once the
// store holds every object publicly and the manifests are committed.
import { expect, test } from "bun:test";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";

const hex = (c: string) => c.repeat(64);
const pin = (path: string, sha: string, extra: Record<string, unknown> = {}) => ({ path, sha256: sha, size: 10, visibility: "public", ...extra });
const cc0 = { licence: "CC0-1.0", source: "self-made", title: "Crate", tags: ["prop"] };

test("catalog lists complete public pins once each, and register sends them only when the store holds them", async () => {
  const root = mkdtempSync(join(tmpdir(), "og-assets-catalog-"));
  try {
    const write = (dir: string, files: unknown[]) => {
      mkdirSync(join(root, dir), { recursive: true });
      writeFileSync(join(root, dir, "og-assets.json"), JSON.stringify({ files }));
    };
    mkdirSync(join(root, "scripts"));
    copyFileSync(join(import.meta.dir, "assets.ts"), join(root, "scripts", "assets.ts"));
    // The same bytes in a showcase and in templates: the templates path names the entry.
    write("showcase/game", [
      pin("assets/Crate[v2].glb", hex("a"), cc0),
      pin("assets/song.ogg", hex("b"), { ...cc0, title: "Song", attribution: "A. Composer", licence: "CC-BY-4.0" }),
      pin("assets/unknown.png", hex("c"), { source: "generated", title: "Unknown" }),
      pin("assets/secret.png", hex("d"), { ...cc0, visibility: "private" }),
      pin("assets/bare.png", hex("e")),
    ]);
    write("templates/kit", [pin("models/Crate[v2].glb", hex("a"), { ...cc0, title: "Kit crate" })]);
    const git = (...args: string[]) => execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();
    git("init", "-q", "-b", "main");
    git("add", ".");
    git("-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", "commit", "-qm", "pins");
    const head = git("rev-parse", "HEAD");

    const stored = new Map<string, { size: number; visibility: string }>([[hex("a"), { size: 10, visibility: "public" }]]);
    const posted: { auth: string | null; body: unknown }[] = [];
    const server = Bun.serve({
      port: 0,
      async fetch(request) {
        const url = new URL(request.url);
        if (url.pathname === "/api/engine-assets/verify") {
          const { objects } = (await request.json()) as { objects: { sha256: string }[] };
          return Response.json({ objects: objects.map(({ sha256 }) => ({ sha256, present: stored.has(sha256), ...stored.get(sha256) })) });
        }
        if (url.pathname === "/api/origin-assets" && request.method === "POST") {
          posted.push({ auth: request.headers.get("authorization"), body: await request.json() });
          return Response.json({ created: posted.length === 1 }, { status: posted.length === 1 ? 201 : 200 });
        }
        return new Response("no", { status: 404 });
      },
    });
    try {
      // Asynchronous, so this process's stub answers while the script waits on it.
      const run = async (env: Record<string, string>, ...args: string[]) => {
        const child = Bun.spawn([process.execPath, join(root, "scripts", "assets.ts"), ...args], {
          cwd: root, stdout: "pipe", stderr: "pipe",
          env: { ...process.env, OG_ASSETS_URL: `http://127.0.0.1:${server.port}`, ORIGIN_ENGINE_CACHE: join(root, ".cache"), OG_ASSETS_KEY: "", OG_PLATFORM_DEVELOPMENT_KEY: "", ...env },
        });
        const [stderr, status] = await Promise.all([new Response(child.stderr).text(), child.exited]);
        return { status, stderr };
      };

      const listed = await run({}, "catalog", "--out", join(root, "index.json"));
      expect(listed.status).toBe(0);
      expect(listed.stderr).toContain("2 catalogue entries");
      const { assets } = JSON.parse(readFileSync(join(root, "index.json"), "utf8"));
      expect(assets).toEqual([
        {
          key: "engine/showcase/game/assets/song.ogg", source: "engine", visibility: "public", title: "Song", kind: "audio", tags: ["prop"],
          version: { store: "engine-assets", sha256: hex("b"), size: 10, name: "song.ogg", license: "CC-BY-4.0", attribution: "A. Composer", provenance: "self-made", revision: head },
        },
        {
          key: "engine/templates/kit/models/crate-v2.glb", source: "engine", visibility: "public", title: "Kit crate", kind: "3d", tags: ["prop"],
          version: { store: "engine-assets", sha256: hex("a"), size: 10, name: "Crate-v2.glb", license: "CC0-1.0", provenance: "self-made", revision: head },
        },
      ]);

      // The store lacks the song: nothing is registered.
      const missing = await run({ OG_ASSETS_KEY: "ogp-test" }, "register");
      expect(missing.status).not.toBe(0);
      expect(missing.stderr).toContain(`engine/showcase/game/assets/song.ogg: the store has no ${hex("b")}`);
      expect(posted).toEqual([]);

      stored.set(hex("b"), { size: 10, visibility: "private" });
      expect((await run({ OG_ASSETS_KEY: "ogp-test" }, "register")).stderr).toContain("as private");
      stored.set(hex("b"), { size: 10, visibility: "public" });
      expect((await run({}, "register", "--dry-run")).status).toBe(0);
      expect(posted).toEqual([]);

      writeFileSync(join(root, "showcase/game/og-assets.json"), readFileSync(join(root, "showcase/game/og-assets.json"), "utf8").replace("Song", "Theme"));
      const dirty = await run({ OG_ASSETS_KEY: "ogp-test" }, "register");
      expect(dirty.stderr).toContain("before registering");
      git("checkout", "--", ".");

      const sent = await run({ OG_ASSETS_KEY: "ogp-test" }, "register");
      expect(sent.status).toBe(0);
      expect(posted.map((p) => p.auth)).toEqual(["Bearer ogp-test", "Bearer ogp-test"]);
      expect(posted.map((p) => p.body).sort((a, b) => ((a as { key: string }).key < (b as { key: string }).key ? -1 : 1))).toEqual(assets);
    } finally {
      server.stop(true);
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
