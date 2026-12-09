// Standalone game server authentication:
// - `standalone` (default): self-issued HS256 JWT tokens using an engine-managed
//   secret key (zero external account platform required).
// - `hs256`: verify external HS256 JWTs signed with a shared secret file.
// - `jwks`: verify external RS256/ES256 JWTs against a JWKS URL (Web Crypto).
// Also provides `signWorldToken` compatible with `og world-server --auth hs256`.

import { createHmac, randomBytes, timingSafeEqual } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { fromBase64Url, toBase64Url } from "./db/types.ts";
import { generateId } from "./db/uuidv7.ts";
import { ServerError } from "./error.ts";

export interface ServerPlayer {
  readonly id: string;
  readonly name: string;
  readonly guest: boolean;
}

export type AuthMode = "standalone" | "hs256" | "jwks";

export interface AuthConfig {
  readonly mode?: AuthMode;
  readonly secret?: Uint8Array;
  readonly secretFile?: string;
  readonly jwksUrl?: string;
  readonly audience?: string;
  readonly issuer?: string;
  /** Allow callers to request a specific player id/name when minting standalone dev sessions. */
  readonly dev?: boolean;
  /** Session token lifetime in seconds (default 7 days). */
  readonly ttlSeconds?: number;
  readonly nowMs?: () => number;
}

const enc = new TextEncoder();
const dec = new TextDecoder("utf-8", { fatal: true });

export function loadOrCreateSecret(secretFile?: string): Uint8Array {
  if (secretFile && existsSync(secretFile)) {
    const raw = readFileSync(secretFile);
    const trimmed = dec.decode(raw).trim();
    const bytes = enc.encode(trimmed);
    if (bytes.byteLength < 32) {
      throw new Error(`secret file '${secretFile}' is ${bytes.byteLength} bytes; use at least 32`);
    }
    return bytes;
  }
  const secret = enc.encode(toBase64Url(randomBytes(36)));
  if (secretFile) {
    mkdirSync(dirname(secretFile), { recursive: true });
    writeFileSync(secretFile, `${dec.decode(secret)}\n`, { mode: 0o600 });
    try {
      chmodSync(secretFile, 0o600);
    } catch {
      // Best-effort on non-POSIX filesystems.
    }
  }
  return secret;
}

/** Sign an HS256 JWT with the given claims and secret. */
export function signHs256Jwt(claims: Record<string, unknown>, secret: Uint8Array): string {
  const header = toBase64Url(enc.encode(JSON.stringify({ alg: "HS256", typ: "JWT" })));
  const payload = toBase64Url(enc.encode(JSON.stringify(claims)));
  const signingInput = `${header}.${payload}`;
  const sig = createHmac("sha256", secret).update(signingInput).digest();
  return `${signingInput}.${toBase64Url(sig)}`;
}

/** Sign an HS256 world-server session token compatible with `og world-server --auth hs256`. */
export function signWorldToken(
  secret: Uint8Array,
  claims: {
    readonly audience: string;
    readonly sub: string;
    readonly name?: string;
    readonly world?: string;
    readonly kind?: number;
    readonly ttlSeconds?: number;
    readonly nowMs?: number;
  },
): string {
  const iat = Math.floor((claims.nowMs ?? Date.now()) / 1000);
  const exp = iat + Math.max(10, claims.ttlSeconds ?? 300);
  return signHs256Jwt(
    {
      aud: claims.audience,
      sub: claims.sub,
      ...(claims.name ? { name: claims.name } : {}),
      ...(claims.world ? { world: claims.world } : {}),
      ...(claims.kind !== undefined ? { kind: claims.kind } : {}),
      iat,
      exp,
    },
    secret,
  );
}

interface JwkRecord {
  readonly kid?: string;
  readonly kty?: string;
  readonly alg?: string;
  readonly n?: string;
  readonly e?: string;
  readonly crv?: string;
  readonly x?: string;
  readonly y?: string;
}

export class ServerAuthenticator {
  readonly mode: AuthMode;
  readonly #secret: Uint8Array | null;
  readonly #jwksUrl: string | undefined;
  readonly #audience: string | undefined;
  readonly #issuer: string | undefined;
  readonly #dev: boolean;
  readonly #ttlSeconds: number;
  readonly #nowMs: () => number;
  #jwksCache: { keys: JwkRecord[]; fetchedAt: number } | null = null;

  constructor(config: AuthConfig = {}) {
    this.mode = config.mode ?? "standalone";
    this.#dev = config.dev === true;
    this.#ttlSeconds = config.ttlSeconds ?? 7 * 24 * 3600;
    this.#nowMs = config.nowMs ?? (() => Date.now());
    this.#audience = config.audience;
    this.#issuer = config.issuer;
    this.#jwksUrl = config.jwksUrl;

    if (this.mode === "standalone") {
      this.#secret = config.secret ?? loadOrCreateSecret(config.secretFile);
    } else if (this.mode === "hs256") {
      if (config.secret) {
        this.#secret = config.secret;
      } else if (config.secretFile) {
        this.#secret = loadOrCreateSecret(config.secretFile);
      } else {
        throw new Error("auth mode 'hs256' requires secret or secretFile");
      }
    } else {
      if (!this.#jwksUrl) throw new Error("auth mode 'jwks' requires jwksUrl");
      this.#secret = null;
    }
  }

  /** Mint a standalone session token for a player (allowed in standalone mode). */
  issueSession(requested?: { readonly player?: string; readonly name?: string }): { readonly token: string; readonly player: ServerPlayer } {
    if (this.mode !== "standalone" || !this.#secret) {
      throw new ServerError("unauthorized", `auth mode '${this.mode}' does not mint standalone sessions`);
    }
    const rawId = this.#dev && typeof requested?.player === "string" && requested.player.trim().length > 0
      ? requested.player.trim().slice(0, 64)
      : `p_${generateId(this.#nowMs()).replace(/-/g, "").slice(0, 20)}`;
    const displayName = typeof requested?.name === "string" && requested.name.trim().length > 0
      ? requested.name.trim().slice(0, 64)
      : this.#dev && requested?.player
        ? rawId
        : `Player-${rawId.slice(-4)}`;
    const iat = Math.floor(this.#nowMs() / 1000);
    const exp = iat + this.#ttlSeconds;
    const token = signHs256Jwt(
      {
        sub: rawId,
        name: displayName,
        guest: true,
        ...(this.#audience ? { aud: this.#audience } : {}),
        ...(this.#issuer ? { iss: this.#issuer } : {}),
        iat,
        exp,
      },
      this.#secret,
    );
    return { token, player: { id: rawId, name: displayName, guest: true } };
  }

  async verifyToken(token: string): Promise<ServerPlayer> {
    const parts = token.split(".");
    if (parts.length !== 3) throw new ServerError("unauthorized", "malformed bearer token");
    const [hPart, pPart, sPart] = parts as [string, string, string];
    let header: { alg?: string; kid?: string };
    let payload: Record<string, unknown>;
    try {
      header = JSON.parse(dec.decode(fromBase64Url(hPart))) as { alg?: string; kid?: string };
      payload = JSON.parse(dec.decode(fromBase64Url(pPart))) as Record<string, unknown>;
    } catch {
      throw new ServerError("unauthorized", "unreadable token payload");
    }

    const signingInput = `${hPart}.${pPart}`;
    const sigBytes = fromBase64Url(sPart);

    if (this.mode === "standalone" || this.mode === "hs256") {
      if (header.alg !== "HS256" || !this.#secret) {
        throw new ServerError("unauthorized", "unsupported token algorithm");
      }
      const expected = createHmac("sha256", this.#secret).update(signingInput).digest();
      if (expected.byteLength !== sigBytes.byteLength || !timingSafeEqual(expected, sigBytes)) {
        throw new ServerError("unauthorized", "invalid token signature");
      }
    } else {
      await this.#verifyJwks(header, signingInput, sigBytes);
    }

    const nowSec = Math.floor(this.#nowMs() / 1000);
    const CLOCK_SKEW_S = 30;
    const exp = payload["exp"];
    if (typeof exp !== "number" || !Number.isFinite(exp)) {
      throw new ServerError("unauthorized", "token missing valid numeric exp claim");
    }
    if (exp + CLOCK_SKEW_S < nowSec) {
      throw new ServerError("unauthorized", "token expired");
    }
    const nbf = payload["nbf"];
    if (nbf !== undefined) {
      if (typeof nbf !== "number" || !Number.isFinite(nbf)) {
        throw new ServerError("unauthorized", "token has invalid nbf claim");
      }
      if (nbf - CLOCK_SKEW_S > nowSec) {
        throw new ServerError("unauthorized", "token not yet valid");
      }
    }
    if (this.#audience !== undefined) {
      const aud = payload["aud"];
      const audMatch = typeof aud === "string"
        ? aud === this.#audience
        : Array.isArray(aud) && aud.some((a) => a === this.#audience);
      if (!audMatch) {
        throw new ServerError("unauthorized", "token audience mismatch");
      }
    }
    if (this.#issuer !== undefined && payload["iss"] !== this.#issuer) {
      throw new ServerError("unauthorized", "token issuer mismatch");
    }
    const sub = payload["sub"];
    if (typeof sub !== "string" || sub.length === 0 || sub.length > 64) {
      throw new ServerError("unauthorized", "token missing valid sub claim");
    }
    const name = typeof payload["name"] === "string" && payload["name"].length > 0 ? payload["name"].slice(0, 64) : sub;
    const guest = payload["guest"] === true;
    return { id: sub, name, guest };
  }

  async #verifyJwks(header: { alg?: string; kid?: string }, signingInput: string, sigBytes: Uint8Array): Promise<void> {
    const keys = await this.#loadJwks();
    const candidates = header.kid ? keys.filter((k) => k.kid === header.kid) : keys;
    const subtle = globalThis.crypto?.subtle;
    if (!subtle) throw new ServerError("unavailable", "Web Crypto subtle API unavailable for JWKS");
    for (const jwk of candidates) {
      try {
        let algo: Record<string, unknown>;
        if (header.alg === "RS256" && jwk.kty === "RSA") {
          algo = { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" };
        } else if (header.alg === "ES256" && jwk.kty === "EC") {
          algo = { name: "ECDSA", namedCurve: "P-256", hash: "SHA-256" };
        } else if (header.alg === "EdDSA" && jwk.kty === "OKP" && jwk.crv === "Ed25519") {
          algo = { name: "Ed25519" };
        } else {
          continue;
        }
        const key = await subtle.importKey("jwk", jwk as JsonWebKey, algo as unknown as AlgorithmIdentifier, false, ["verify"]);
        const ok = await subtle.verify(algo as unknown as AlgorithmIdentifier, key, sigBytes as BufferSource, enc.encode(signingInput));
        if (ok) return;
      } catch {
        continue;
      }
    }
    throw new ServerError("unauthorized", "token failed JWKS verification");
  }

  async #loadJwks(): Promise<JwkRecord[]> {
    const now = this.#nowMs();
    if (this.#jwksCache && now - this.#jwksCache.fetchedAt < 300_000) {
      return this.#jwksCache.keys;
    }
    const res = await fetch(this.#jwksUrl!);
    if (!res.ok) throw new ServerError("unavailable", `JWKS fetch failed (HTTP ${res.status})`);
    const body = (await res.json()) as { keys?: JwkRecord[] };
    const keys = Array.isArray(body.keys) ? body.keys : [];
    this.#jwksCache = { keys, fetchedAt: now };
    return keys;
  }
}
