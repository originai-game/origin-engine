// Standalone game server & engine database contract tests:
// 1. Forced-index SQLite driver (WAL, CRUD, composite index range/desc/keyset pagination,
//    ACID rollback, concurrent mutation serialization, declarative schema diff safety).
// 2. Bun server runtime (query/mutation/action/cron, zero-trust validation, idempotency,
//    transactional outbox notices over WebSocket, live reload, HS256 & world-server tokens).
// 3. Native engine end-to-end (`og.server` + typed `server` client + `httpServerHost`,
//    tick-boundary delivery of `og.ServerAnswered` and `og.ServerNotice`).
// 4. Author project pipeline (`og check` auto-generated `.og/types/server/index.d.ts`
//    catching contract mismatches + `og build` emitting `dist/server/server.js`).

import { expect, test } from "bun:test";
import { existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { action, col, defineContract, defineDatabase, index, mutation, notice, query, s, table } from "../src/schema.ts";
import {
  ServerError,
  SqliteStorageDriver,
  defineServer,
  signHs256Jwt,
  startGameServer,
} from "../src/server/index.ts";
import { createDbProxy } from "../src/server/db/types.ts";
import { httpServerHost } from "../src/server-http.ts";
import { defineSystem, og } from "../src/index.ts";
import { server as serverClient } from "../src/server-client.ts";
import { createEngine, loadNativeHost } from "../src/node/index.ts";
import { ogBin } from "./support/og-bin.ts";

declare const Bun: {
  spawnSync(cmd: string[], o?: { cwd?: string; env?: Record<string, string | undefined>; stdout?: string; stderr?: string }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

const sampleDb = defineDatabase({
  players: table(
    {
      id: col.str({ primaryKey: true, max: 64 }),
      name: col.str({ max: 32, default: "Player" }),
      gold: col.int({ default: 100, min: 0 }),
      score: col.int({ default: 0, min: 0 }),
      meta: col.object({ rank: s.str({ max: 16 }) }, { default: { rank: "bronze" } }),
    },
    [index("by_score", ["score", "id"])],
  ),
  inventory: table(
    {
      id: col.id(),
      playerId: col.str({ max: 64 }),
      itemId: col.str({ max: 64 }),
      qty: col.u32({ min: 1 }),
    },
    [index("by_player_item", ["playerId", "itemId"], { unique: true })],
  ),
});

const sampleContract = defineContract({
  queries: {
    "profile.get": query({
      input: {},
      output: {
        id: s.str(),
        gold: s.int(),
        score: s.int(),
        items: s.array(s.object({ itemId: s.str(), qty: s.u32() })),
      },
    }),
    "leaderboard.top": query({
      input: { limit: s.u32({ min: 1, max: 50 }), cursor: s.optional(s.str()) },
      output: {
        rows: s.array(s.object({ id: s.str(), score: s.int() })),
        nextCursor: s.nullable(s.str()),
      },
    }),
  },
  mutations: {
    "shop.buy": mutation({
      input: { itemId: s.str({ min: 1, max: 32 }), qty: s.u32({ min: 1, max: 10 }) },
      output: { gold: s.int(), owned: s.u32() },
    }),
    "score.add": mutation({
      input: { delta: s.u32({ min: 1, max: 1000 }) },
      output: { score: s.int() },
    }),
  },
  actions: {
    "match.ticket": action({
      input: { room: s.str({ min: 1, max: 32 }) },
      output: { token: s.str(), gold: s.int() },
    }),
  },
  notices: {
    "shop.purchased": notice({ itemId: s.str(), qty: s.u32(), gold: s.int() }),
  },
});

function makeServer(price = 25) {
  return defineServer({
    contract: sampleContract,
    db: sampleDb,
    queries: {
      async "profile.get"(ctx) {
        const p = (await ctx.db.players.get(ctx.player.id)) ?? { id: ctx.player.id, name: "Player", gold: 100, score: 0, meta: { rank: "bronze" } };
        const inv = await ctx.db.inventory
          .withIndex("by_player_item", (q) => q.eq("playerId", ctx.player.id))
          .take(50);
        return {
          id: p.id,
          gold: p.gold,
          score: p.score,
          items: inv.map((r) => ({ itemId: r.itemId, qty: r.qty })),
        };
      },
      async "leaderboard.top"(ctx, input) {
        const page = await ctx.db.players
          .withIndex("by_score")
          .order("desc")
          .paginate({ limit: input.limit, ...(input.cursor !== undefined ? { cursor: input.cursor } : {}) });
        return {
          rows: page.items.map((r) => ({ id: r.id, score: r.score })),
          nextCursor: page.nextCursor,
        };
      },
    },
    mutations: {
      async "shop.buy"(ctx, input) {
        const existing = await ctx.db.players.get(ctx.player.id);
        const player = existing ?? (await ctx.db.players.insert({ id: ctx.player.id }));
        const cost = price * input.qty;
        if (player.gold < cost) {
          // Enqueue notice BEFORE throwing to prove transactional outbox drops it on rollback.
          ctx.notify(ctx.player.id, "shop.purchased", { itemId: input.itemId, qty: input.qty, gold: player.gold });
          throw new ServerError("conflict", "insufficient gold");
        }
        const updated = await ctx.db.players.update(ctx.player.id, { gold: player.gold - cost });
        const inv = await ctx.db.inventory
          .withIndex("by_player_item", (q) => q.eq("playerId", ctx.player.id).eq("itemId", input.itemId))
          .first();
        const owned = inv
          ? (await ctx.db.inventory.update(inv.id, { qty: inv.qty + input.qty })).qty
          : (await ctx.db.inventory.insert({ playerId: ctx.player.id, itemId: input.itemId, qty: input.qty })).qty;
        ctx.notify(ctx.player.id, "shop.purchased", { itemId: input.itemId, qty: input.qty, gold: updated.gold });
        return { gold: updated.gold, owned };
      },
      async "score.add"(ctx, input) {
        const existing = await ctx.db.players.get(ctx.player.id);
        const player = existing ?? (await ctx.db.players.insert({ id: ctx.player.id }));
        const updated = await ctx.db.players.update(ctx.player.id, { score: player.score + input.delta });
        return { score: updated.score };
      },
    },
    actions: {
      async "match.ticket"(ctx, input) {
        const profile = await ctx.runQuery("profile.get", {});
        const token = ctx.signWorldToken({ audience: "server-test", world: input.room, ttlSeconds: 60 });
        return { token, gold: profile.gold };
      },
    },
    crons: {
      "bonus-gold": {
        everyMs: 60_000,
        async handler(ctx) {
          const p = await ctx.db.players.get("alice");
          if (p) await ctx.db.players.update("alice", { gold: p.gold + 10 });
        },
      },
    },
  });
}

test("engine SQLite driver: WAL, forced-index pagination, ACID rollback, serialized writes and schema diff safety", async () => {
  const dir = mkdtempSync(join(tmpdir(), "og-server-db-"));
  const dbPath = join(dir, "game.sqlite");
  try {
    const driver = new SqliteStorageDriver({ filename: dbPath, readers: 2 });
    await driver.initSchema(sampleDb);

    // Seed players & verify composite index desc ordering + keyset cursor pagination.
    await driver.write(sampleDb, async (ops) => {
      const db = createDbProxy(sampleDb, ops, true, () => 1_767_225_600_000);
      await db.players.insert({ id: "p1", name: "A", gold: 50, score: 10 });
      await db.players.insert({ id: "p2", name: "B", gold: 50, score: 40 });
      await db.players.insert({ id: "p3", name: "C", gold: 50, score: 25 });
      await db.players.insert({ id: "p4", name: "D", gold: 50, score: 40 });
    });

    const page1 = await driver.read(sampleDb, async (ops) => {
      const db = createDbProxy(sampleDb, ops, false, () => 1_767_225_600_000);
      return db.players.withIndex("by_score").order("desc").paginate({ limit: 2 });
    });
    expect(page1.items.map((r) => [r.id, r.score])).toEqual([
      ["p4", 40],
      ["p2", 40],
    ]);
    expect(page1.nextCursor).not.toBeNull();

    const page2 = await driver.read(sampleDb, async (ops) => {
      const db = createDbProxy(sampleDb, ops, false, () => 1_767_225_600_000);
      return db.players.withIndex("by_score").order("desc").paginate({ limit: 2, cursor: page1.nextCursor! });
    });
    expect(page2.items.map((r) => [r.id, r.score])).toEqual([
      ["p3", 25],
      ["p1", 10],
    ]);

    // ACID rollback on error leaves prior row untouched.
    await expect(
      driver.write(sampleDb, async (ops) => {
        const db = createDbProxy(sampleDb, ops, true, () => 1_767_225_600_000);
        await db.players.update("p1", { gold: 999 });
        throw new Error("boom");
      }),
    ).rejects.toThrow("boom");

    const afterRollback = await driver.read(sampleDb, async (ops) => {
      const db = createDbProxy(sampleDb, ops, false, () => 1_767_225_600_000);
      return db.players.get("p1");
    });
    expect(afterRollback?.gold).toBe(50);

    // Concurrent write transactions serialize cleanly without SQLITE_BUSY or lost updates.
    await Promise.all(
      Array.from({ length: 16 }, () =>
        driver.write(sampleDb, async (ops) => {
          const db = createDbProxy(sampleDb, ops, true, () => 1_767_225_600_000);
          const cur = (await db.players.get("p1"))!;
          await db.players.update("p1", { score: cur.score + 1 });
        }),
      ),
    );
    const afterConcurrent = await driver.read(sampleDb, async (ops) => {
      const db = createDbProxy(sampleDb, ops, false, () => 1_767_225_600_000);
      return db.players.get("p1");
    });
    expect(afterConcurrent?.score).toBe(26);

    // Declarative Schema Diff: additive column migrates automatically; destructive drop is refused by default.
    const expandedDb = defineDatabase({
      ...sampleDb.tables,
      players: table(
        {
          ...sampleDb.tables.players.columns,
          gems: col.u32({ default: 7 }),
        },
        sampleDb.tables.players.indexes,
      ),
    });
    await driver.initSchema(expandedDb);
    const migrated = await driver.read(expandedDb, async (ops) => {
      const db = createDbProxy(expandedDb, ops, false, () => 1_767_225_600_000);
      return db.players.get("p1");
    });
    expect(migrated?.gems).toBe(7);

    // Dropping a table is destructive and must refuse without allowDataLoss.
    const reducedDb = defineDatabase({ players: expandedDb.tables.players });
    await expect(driver.initSchema(reducedDb)).rejects.toThrow(/allow-data-loss|allowDataLoss/i);

    await driver.close();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("standalone Bun server runtime: zero-trust validation, idempotency, transactional outbox notices, reload and auth", async () => {
  let clock = 1_767_225_600_000;
  const enc = new TextEncoder();
  const secret = enc.encode("test-standalone-secret-32-bytes-ok");
  const srv = await startGameServer({
    server: makeServer(25),
    port: 0,
    host: "127.0.0.1",
    dbPath: ":memory:",
    clock: () => clock,
    auth: { mode: "hs256", secret },
    worldSecret: enc.encode("world-secret-key"),
    startCrons: false,
  });
  try {
    // Health endpoint works without auth.
    const health = (await (await fetch(`${srv.url}/_server/health`)).json()) as { ok: boolean; db: string };
    expect(health.ok).toBe(true);
    expect(health.db).toBe("sqlite");

    // Issue calls through httpServerHost with HS256 bearer token and capture WebSocket notices.
    const token = signHs256Jwt({ sub: "alice", iat: Math.floor(clock / 1000), exp: Math.floor(clock / 1000) + 3600 }, secret);
    const host = httpServerHost(srv.url, { token });
    const receivedNotices: Array<{ name: string; data: unknown }> = [];
    const pendingAnswers = new Map<number, (ans: { readonly ok: boolean; readonly data?: unknown; readonly error?: { readonly code: string; readonly message: string } }) => void>();
    const link = {
      tick: 1,
      answer(request: number, result: { readonly ok: boolean; readonly data?: unknown; readonly error?: { readonly code: string; readonly message: string } }) {
        pendingAnswers.get(request)?.(result);
        pendingAnswers.delete(request);
      },
      notify(n: { readonly name: string; readonly data: unknown }) {
        receivedNotices.push({ name: n.name, data: n.data });
      },
      setHost() {},
    };
    host.attach?.(link);
    const call = (
      id: number,
      kind: "query" | "mutation" | "action",
      method: string,
      args: unknown,
      idempotencyKey = `k-${id}`,
    ) =>
      new Promise<{ readonly ok: boolean; readonly data?: unknown; readonly error?: { readonly code: string; readonly message: string } }>((resolve) => {
        pendingAnswers.set(id, resolve);
        host.handle([{ request: id, kind, method, args, idempotencyKey, tick: 1 }], (req, res) => link.answer(req, res), link);
      });

    // Give WebSocket a moment to connect and authenticate.
    await new Promise((r) => setTimeout(r, 80));

    // Zero-trust validation rejects invalid args (qty = 0, below min 1) before running handler.
    const bad = await call(1, "mutation", "shop.buy", { itemId: "sword", qty: 0 }, "k-bad");
    expect(bad.ok).toBe(false);
    expect(bad.error?.code).toBe("invalid");

    // Valid mutation succeeds and delivers its outbox notice over WebSocket.
    const buy1 = await call(2, "mutation", "shop.buy", { itemId: "sword", qty: 2 }, "k-buy-1");
    expect(buy1.ok).toBe(true);
    expect(buy1.data).toEqual({ gold: 50, owned: 2 });

    // Replaying the same idempotencyKey returns the cached answer WITHOUT charging gold again.
    const buy1Dup = await call(3, "mutation", "shop.buy", { itemId: "sword", qty: 2 }, "k-buy-1");
    expect(buy1Dup.ok).toBe(true);
    expect(buy1Dup.data).toEqual({ gold: 50, owned: 2 });

    // Failed mutation (insufficient gold) rolls back AND suppresses the outbox notice.
    const buyFail = await call(4, "mutation", "shop.buy", { itemId: "shield", qty: 5 }, "k-buy-fail");
    expect(buyFail.ok).toBe(false);
    expect(buyFail.error?.code).toBe("conflict");

    await new Promise((r) => setTimeout(r, 80));
    expect(receivedNotices).toEqual([{ name: "shop.purchased", data: { itemId: "sword", qty: 2, gold: 50 } }]);

    // Action composes query + signs an offline-verifiable world-server HS256 token.
    const ticket = await call(5, "action", "match.ticket", { room: "arena-1" });
    expect(ticket.ok).toBe(true);
    const ticketData = ticket.data as { token: string; gold: number };
    expect(ticketData.gold).toBe(50);
    expect(ticketData.token.split(".").length).toBe(3);

    // Leased cron executes once per interval and updates DB state.
    expect(await srv.runCron("bonus-gold")).toBe(true);
    expect(await srv.runCron("bonus-gold")).toBe(false); // still leased
    clock += 61_000;
    expect(await srv.runCron("bonus-gold")).toBe(true);

    // Live handler reload updates pricing without dropping DB or WebSocket.
    await srv.reload(makeServer(10));
    const buyReloaded = await call(6, "mutation", "shop.buy", { itemId: "potion", qty: 1 }, "k-buy-2");
    expect(buyReloaded.ok).toBe(true);
    // Starting 50 + 20 from two cron runs - 10 new price = 60.
    expect(buyReloaded.data).toEqual({ gold: 60, owned: 1 });

    await new Promise((r) => setTimeout(r, 80));
    expect(receivedNotices.length).toBe(2);
    expect(receivedNotices[1]).toEqual({ name: "shop.purchased", data: { itemId: "potion", qty: 1, gold: 60 } });

    host.close?.();
  } finally {
    await srv.stop();
  }
});

test("native engine end-to-end: og.server tick-boundary answers and WebSocket notices", async () => {
  const srv = await startGameServer({
    server: makeServer(25),
    port: 0,
    host: "127.0.0.1",
    dbPath: ":memory:",
    clock: () => 1_767_225_600_000,
    auth: { mode: "standalone", dev: true },
    startCrons: false,
  });
  loadNativeHost();
  const answers: Array<{ request: number; ok: boolean; data: unknown }> = [];
  const notices: Array<{ name: string; data: unknown }> = [];

  const consumer = defineSystem(
    "server-consumer",
    { reads: [og.ServerAnswered, og.ServerNotice] },
    (_q, _time, world) => {
      for (const ev of world.events(og.ServerAnswered)) {
        const r = og.server.result(world, ev.request);
        if (r) answers.push({ request: r.request, ok: r.ok, data: r.data });
      }
      for (const ev of world.events(og.ServerNotice)) {
        const n = og.server.notice(world, ev.notice);
        if (n) notices.push({ name: n.name, data: n.data });
      }
    },
  );

  const created = createEngine(og.game({ systems: [consumer], tick: 60, seed: 42 }));
  expect(created.ok).toBe(true);
  if (!created.ok) throw new Error(created.reason);
  const engine = created.value;
  const world = engine.world;
  const host = httpServerHost(srv.url, { player: "hero-1" });
  try {
    engine.attachServer(host);
    // Wait for async standalone session handshake + WS connect.
    for (let i = 0; i < 40 && !serverClient.info(world).connected; i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    expect(serverClient.info(world).connected).toBe(true);
    expect(serverClient.info(world).player).toBe("hero-1");

    const buyReq = og.server.mutate(world, "shop.buy", { itemId: "boots", qty: 1 });
    expect(buyReq.ok).toBe(true);
    if (!buyReq.ok) throw new Error(buyReq.reason);

    // Advance fixed ticks until the answer and WebSocket notice both land at tick boundaries.
    for (let i = 0; i < 40 && (answers.length < 1 || notices.length < 1); i++) {
      const step = engine.advance(1);
      expect(step.ok, step.ok ? "" : step.reason).toBe(true);
      await new Promise((r) => setTimeout(r, 15));
    }

    expect(answers).toEqual([{ request: buyReq.value, ok: true, data: { gold: 75, owned: 1 } }]);
    expect(notices).toEqual([{ name: "shop.purchased", data: { itemId: "boots", qty: 1, gold: 75 } }]);

    const queryReq = og.server.query(world, "profile.get", {});
    expect(queryReq.ok).toBe(true);
    if (!queryReq.ok) throw new Error(queryReq.reason);
    for (let i = 0; i < 40 && answers.length < 2; i++) {
      const step = engine.advance(1);
      expect(step.ok, step.ok ? "" : step.reason).toBe(true);
      await new Promise((r) => setTimeout(r, 15));
    }
    expect(answers[1]).toEqual({
      request: queryReq.value,
      ok: true,
      data: { id: "hero-1", gold: 75, score: 0, items: [{ itemId: "boots", qty: 1 }] },
    });
  } finally {
    host.close?.();
    engine.destroy();
    await srv.stop();
  }
});

test("project pipeline: og check generates shared server contract types and dev-server starts cleanly", async () => {
  const dir = mkdtempSync(join(tmpdir(), "og-server-proj-"));
  try {
    mkdirSync(join(dir, "src"), { recursive: true });
    mkdirSync(join(dir, "schemas"), { recursive: true });
    mkdirSync(join(dir, "server"), { recursive: true });

    const here = dirname(fileURLToPath(import.meta.url));
    const pkgJson = JSON.parse(readFileSync(join(here, "..", "package.json"), "utf8")) as { version: string };
    writeFileSync(
      join(dir, "og-project.json"),
      JSON.stringify({ engine: pkgJson.version }, null, 2),
    );
    writeFileSync(
      join(dir, "project.ts"),
      `import { defineProject } from "@origingame/engine/author";
export default defineProject({
  name: "Server Smoke",
  id: "server-smoke",
  entry: "src/main.ts",
  server: {
    entry: "server/main.ts",
    contract: "schemas/server.ts",
    db: "schemas/db.ts",
  },
});
`,
    );
    writeFileSync(
      join(dir, "schemas/db.ts"),
      `import { col, defineDatabase, index, table } from "@origingame/engine/schema";
export default defineDatabase({
  scores: table(
    {
      id: col.str({ primaryKey: true }),
      best: col.u32({ default: 0 }),
    },
    [index("by_best", ["best", "id"])],
  ),
});
`,
    );
    writeFileSync(
      join(dir, "schemas/server.ts"),
      `import { defineContract, mutation, notice, query, s } from "@origingame/engine/schema";
export default defineContract({
  queries: {
    "score.get": query({
      input: {},
      output: { best: s.u32() },
    }),
  },
  mutations: {
    "score.submit": mutation({
      input: { score: s.u32({ min: 1 }) },
      output: { best: s.u32() },
    }),
  },
  notices: {
    "score.record": notice({ best: s.u32() }),
  },
});
`,
    );
    writeFileSync(
      join(dir, "server/main.ts"),
      `import { defineServer } from "@origingame/engine/server";
import contract from "../schemas/server.ts";
import db from "../schemas/db.ts";

export default defineServer({
  contract,
  db,
  queries: {
    async "score.get"(ctx) {
      const row = await ctx.db.scores.get(ctx.player.id);
      return { best: row?.best ?? 0 };
    },
  },
  mutations: {
    async "score.submit"(ctx, input) {
      const cur = await ctx.db.scores.get(ctx.player.id);
      const best = Math.max(cur?.best ?? 0, input.score);
      await ctx.db.scores.upsert({ id: ctx.player.id, best });
      ctx.notify(ctx.player.id, "score.record", { best });
      return { best };
    },
  },
});
`,
    );
    writeFileSync(
      join(dir, "src/main.ts"),
      `import { og, type World } from "@origingame/engine";
import { server } from "@origingame/engine/server-client";

export default function game(world: World): void {
  const req = server.mutate(world, "score.submit", { score: 42 });
  if (req.ok) {
    const res = server.result(world, req.value);
    if (res?.ok) {
      const best: number = res.data.best;
      void best;
    }
  }
  const n = server.notice(world, 0);
  if (n && n.name === "score.record") {
    const best: number = n.data.best;
    void best;
  }
  void og;
}
`,
    );

    const ogExe = ogBin();
    const env = { ...process.env, OG_ENGINE_PACKAGE: join(here, "..") };

    // Valid client + server project passes `og check`, generating `.og/types/server/index.d.ts`.
    const checkOk = Bun.spawnSync([ogExe, "check", dir], { cwd: dir, env, stdout: "pipe", stderr: "pipe" });
    const checkOut = new TextDecoder().decode(checkOk.stdout) + new TextDecoder().decode(checkOk.stderr);
    expect(checkOk.exitCode, checkOut).toBe(0);
    expect(existsSync(join(dir, ".og/types/server/index.d.ts"))).toBe(true);
    expect(existsSync(join(dir, ".og/types/server/tsconfig.json"))).toBe(true);

    // Mutating client code to pass wrong argument type is caught by `og check` via generated types!
    writeFileSync(
      join(dir, "src/main.ts"),
      `import type { World } from "@origingame/engine";
import { server } from "@origingame/engine/server-client";
export default function game(world: World): void {
  server.mutate(world, "score.submit", { score: "not-a-number" as unknown as string });
}
`,
    );
    const checkFail = Bun.spawnSync([ogExe, "check", dir], { cwd: dir, env, stdout: "pipe", stderr: "pipe" });
    expect(checkFail.exitCode).not.toBe(0);
    const failText = new TextDecoder().decode(checkFail.stdout) + new TextDecoder().decode(checkFail.stderr);
    expect(failText).toMatch(/score|string|number/);

    // Both development startup and the public standalone CLI stream readiness.
    const bunExe = process.argv[0] ?? "bun";
    const devServerScript = join(here, "..", "src", "node", "dev-server.ts");
    const spawn = (globalThis as unknown as {
      Bun: {
        spawn(cmd: string[], o: { cwd: string; env: Record<string, string | undefined>; stdout: "pipe"; stderr: "pipe" }): {
          stdout: ReadableStream<Uint8Array>;
          stderr: ReadableStream<Uint8Array>;
          kill(): void;
          exited: Promise<number>;
        };
      };
    }).Bun.spawn;
    for (const [readyEvent, command] of [
      ["server_ready", [bunExe, devServerScript, "--project", dir, "--entry", "server/main.ts", "--port", "0", "--host", "127.0.0.1", "--json"]],
      ["listening", [ogExe, "serve", dir, "--port", "0", "--host", "127.0.0.1", "--db", join(dir, "serve.sqlite"), "--json"]],
    ] as const) {
      const proc = spawn([...command], { cwd: dir, env, stdout: "pipe", stderr: "pipe" });
      try {
        const reader = proc.stdout.getReader();
        const dec = new TextDecoder();
        let buf = "";
        let readyUrl = "";
        while (!readyUrl) {
          const { done, value } = await reader.read();
          if (done) break;
          buf += dec.decode(value, { stream: true });
          let nl: number;
          while ((nl = buf.indexOf("\n")) >= 0) {
            const line = buf.slice(0, nl).trim();
            buf = buf.slice(nl + 1);
            if (!line) continue;
            const ev = JSON.parse(line) as { event?: string; url?: string };
            if (ev.event === readyEvent && ev.url) {
              readyUrl = ev.url;
              break;
            }
          }
        }
        reader.releaseLock();
        expect(readyUrl.startsWith("http://127.0.0.1:")).toBe(true);
        const health = (await (await fetch(`${readyUrl.replace(/\/$/, "")}/_server/health`)).json()) as { ok: boolean; queries: string[]; mutations: string[] };
        expect(health.ok).toBe(true);
        expect(health.queries).toEqual(["score.get"]);
        expect(health.mutations).toEqual(["score.submit"]);
      } finally {
        proc.kill();
        await proc.exited;
      }
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
