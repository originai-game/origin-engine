import { describe, expect, test } from "bun:test";
import { ServerAuthenticator, signHs256Jwt } from "../src/server/auth.ts";
import { buildKeysetCursorSql } from "../src/server/db/cursor.ts";
import { SqliteStorageDriver } from "../src/server/db/sqlite.ts";
import { col, defineDatabase, index, table } from "../src/server-schema.ts";

describe("ServerAuthenticator parity with og-shared::auth", () => {
  test("accepts RFC 7519 array aud and 30s clock skew on exp/nbf", async () => {
    const secret = new Uint8Array(32).fill(7);
    const nowMs = 1_700_000_000_000;
    const nowSec = Math.floor(nowMs / 1000);
    const auth = new ServerAuthenticator({
      mode: "hs256",
      secret,
      audience: "game-api",
      nowMs: () => nowMs,
    });
    const token = signHs256Jwt(
      {
        sub: "p_1",
        aud: ["other-aud", "game-api"],
        nbf: nowSec + 20, // within 30s skew
        exp: nowSec - 20, // within 30s skew
      },
      secret,
    );
    const player = await auth.verifyToken(token);
    expect(player.id).toBe("p_1");

    const expired = signHs256Jwt({ sub: "p_1", aud: ["game-api"], exp: nowSec - 31 }, secret);
    await expect(auth.verifyToken(expired)).rejects.toThrow(/expired/);
  });

  test("verifies EdDSA (Ed25519 OKP) JWKS tokens", async () => {
    const kp = (await crypto.subtle.generateKey("Ed25519", true, ["sign", "verify"])) as CryptoKeyPair;
    const pubJwk = await crypto.subtle.exportKey("jwk", kp.publicKey);
    const enc = new TextEncoder();
    const toB64Url = (b: Uint8Array) => {
      let bin = "";
      for (const byte of b) bin += String.fromCharCode(byte);
      return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    };
    const header = toB64Url(enc.encode(JSON.stringify({ alg: "EdDSA", kid: "k1", typ: "JWT" })));
    const nowMs = 1_700_000_000_000;
    const payload = toB64Url(
      enc.encode(JSON.stringify({ sub: "ed_user", aud: ["world"], exp: Math.floor(nowMs / 1000) + 60 })),
    );
    const input = `${header}.${payload}`;
    const sig = new Uint8Array(await crypto.subtle.sign("Ed25519", kp.privateKey, enc.encode(input)));
    const jwt = `${input}.${toB64Url(sig)}`;

    type BunServeFn = (opts: { port: number; fetch: () => Response }) => { port: number; stop(close?: boolean): void };
    const bunServe = (globalThis as unknown as { Bun: { serve: BunServeFn } }).Bun.serve;
    const server = bunServe({
      port: 0,
      fetch() {
        return Response.json({ keys: [{ ...pubJwk, kid: "k1", alg: "EdDSA" }] });
      },
    });
    try {
      const auth = new ServerAuthenticator({
        mode: "jwks",
        jwksUrl: `http://127.0.0.1:${server.port}/jwks.json`,
        audience: "world",
        nowMs: () => nowMs,
      });
      const player = await auth.verifyToken(jwt);
      expect(player.id).toBe("ed_user");
    } finally {
      server.stop(true);
    }
  });
});

describe("Server DB NULL-safe keyset pagination and idempotency expiry", () => {
  test("SQLite DESC pagination visits NULL rows without dropping them and rejects expired idempotency entries", async () => {
    const db = defineDatabase({
      scores: table(
        {
          id: col.str({ primaryKey: true }),
          score: col.int({ optional: true }),
        },
        [index("by_score", ["score"])],
      ),
    });
    const driver = new SqliteStorageDriver({ filename: ":memory:" });
    try {
      await driver.initSchema(db);
      await driver.write(db, async (ops) => {
        await ops.insert("scores", { id: "a", score: 100 });
        await ops.insert("scores", { id: "b", score: 50 });
        await ops.insert("scores", { id: "c", score: null });
        await ops.insert("scores", { id: "d", score: null });
        await ops.idempotencySet("p1", "k1", new Uint8Array([1, 2, 3]), 1000);
        // Live at t=500, expired at t=1500.
        expect(await ops.idempotencyGet("p1", "k1", 500)).toEqual(new Uint8Array([1, 2, 3]));
        expect(await ops.idempotencyGet("p1", "k1", 1500)).toBeNull();
      });

      const collectAll = async (order: "asc" | "desc") => {
        const ids: string[] = [];
        let cursor: string | null = null;
        for (let page = 0; page < 10; page++) {
          const res = await driver.read(db, (ops) =>
            ops.queryIndex("scores", { indexName: "by_score", fields: ["score"], conditions: [], order, limit: 1, cursor }),
          );
          for (const item of res.items) ids.push(String(item["id"]));
          if (!res.nextCursor) break;
          cursor = res.nextCursor;
        }
        return ids;
      };

      // ASC NULLS FIRST: c, d (NULLs), then b (50), then a (100).
      expect(await collectAll("asc")).toEqual(["c", "d", "b", "a"]);
      // DESC NULLS LAST: a (100), then b (50), then d, c (NULLs).
      expect(await collectAll("desc")).toEqual(["a", "b", "d", "c"]);

      // Postgres SQL builder emits explicit NULL-inclusive DESC branch.
      const pgParams: unknown[] = [];
      const sql = buildKeysetCursorSql(
        ["score", "id"],
        [50, "b"],
        "desc",
        (c) => `"${c}"`,
        (v) => {
          pgParams.push(v);
          return `$${pgParams.length}`;
        },
        "FALSE",
      );
      expect(sql).toContain(`"score" IS NULL`);
    } finally {
      await driver.close();
    }
  });
});
