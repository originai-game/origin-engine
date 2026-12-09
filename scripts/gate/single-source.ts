#!/usr/bin/env bun
/**
 * Single-source, anti-island, and anti-shim structural invariants (fast < 1s,
 * zero Cargo invocation, runs in `quick`):
 *
 * 1. CLI Action Registry <-> Implementation Parity:
 *    - Every CLI flag match arm in `crates/og-cli/src/commands/**` and
 *      `crates/og-cli/src/device.rs` is declared in `action/registry.rs`
 *      or a typed `*Req` struct.
 * 2. Platform Journal Kinds Parity (Rust <-> TS Replay):
 *    - Every `journal_handed(` / `.handed(` literal kind across
 *      `crates/og-runtime/src/**` is in `JOURNAL_KINDS` (`host/platform.rs`).
 *    - `packages/engine/src/node/replay.ts` explicitly handles every kind in
 *      `JOURNAL_KINDS` and throws on unknown kind (no silent fallback to
 *      `og_platform_notify`).
 * 3. Cross-Language Protocol Constants Parity:
 *    - `MAX_MESSAGE` (`crates/og-shared/src/protocol.rs`) and WebTransport
 *      stream frame limit (`4 * MAX_MESSAGE` in `crates/og-shared/src/wt.rs`)
 *      equal `MAX_FRAME` (`packages/engine/src/web/worker/shared.ts`, 65536).
 * 4. Runtime `og.load.*` <-> Bundle-Release Registry Completeness:
 *    - Exact bijection between `pub fn og_load_*` definitions across
 *      `crates/og-runtime/src/**` and `ASSET_LOADERS` in
 *      `crates/og-runtime/src/world/assets/release.rs`.
 * 5. Single-Owner Mechanism Guards:
 *    - No direct `IdFrame` `.depth[` reads/non-EMPTY_DEPTH writes in
 *      `crates/og-runtime/src/author/`.
 *    - No `.two_channel(` checks in `crates/og-render/src/renderer/uploads/`.
 *    - Deleted duplicate helpers (`map_regions`, `map_colliders`,
 *      `collision_rects` in `og-tilemap`; `CREASE_DEGREES` and non-surface
 *      `corner_normals` in `og-shape`) cannot be reintroduced.
 *    - No `.to_json(` in `crates/og-runtime/src/host/platform/` outside `dump`.
 *    - `crates/og-ecs/src/state.rs` trailer tag-order check uses `assert!`,
 *      never `debug_assert!`.
 * 6. Anti-Shim / Anti-Backward-Compat Guard:
 *    - No `#[deprecated` attributes or explicit backward-compat shim markers
 *      (`backward_compat`, `backwards_compat`, `compat_shim`, `legacy_fallback`)
 *      in production source files.
 */
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";

function rel(root: string, filePath: string): string {
  return relative(root, filePath).replaceAll("\\", "/");
}

function walkFiles(dir: string, ext: string): string[] {
  const out: string[] = [];
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walkFiles(full, ext));
    else if (entry.isFile() && entry.name.endsWith(ext)) out.push(full);
  }
  return out.sort();
}

/**
 * Strips Rust comments (`//` and nested `/* ... *\/`) while preserving string
 * literals and exact line numbers.
 */
function stripRustComments(src: string): string {
  let out = "";
  let i = 0;
  let blockDepth = 0;
  let inString = false;
  let rawHashes = -1;

  while (i < src.length) {
    const ch = src[i]!;
    const next = src[i + 1];

    if (blockDepth > 0) {
      if (ch === "/" && next === "*") {
        blockDepth++;
        out += "  ";
        i += 2;
      } else if (ch === "*" && next === "/") {
        blockDepth--;
        out += "  ";
        i += 2;
      } else {
        out += ch === "\n" ? "\n" : " ";
        i++;
      }
      continue;
    }

    if (rawHashes >= 0) {
      out += ch;
      if (ch === '"') {
        let h = 0;
        while (h < rawHashes && src[i + 1 + h] === "#") h++;
        if (h === rawHashes) {
          out += "#".repeat(rawHashes);
          i += 1 + rawHashes;
          rawHashes = -1;
          continue;
        }
      }
      i++;
      continue;
    }

    if (inString) {
      out += ch;
      if (ch === "\\" && i + 1 < src.length) {
        out += src[i + 1]!;
        i += 2;
        continue;
      }
      if (ch === '"') inString = false;
      i++;
      continue;
    }

    if (ch === "/" && next === "/") {
      while (i < src.length && src[i] !== "\n") {
        out += " ";
        i++;
      }
      continue;
    }

    if (ch === "/" && next === "*") {
      blockDepth = 1;
      out += "  ";
      i += 2;
      continue;
    }

    // Raw string literals: r"...", r#"..."#, br#"..."#
    if (ch === "r" && (i === 0 || !/[A-Za-z0-9_]/.test(src[i - 1]!))) {
      let j = i + 1;
      while (src[j] === "#") j++;
      if (src[j] === '"') {
        rawHashes = j - (i + 1);
        out += src.slice(i, j + 1);
        i = j + 1;
        continue;
      }
    }

    if (ch === '"') {
      inString = true;
      out += ch;
      i++;
      continue;
    }

    out += ch;
    i++;
  }
  return out;
}

/**
 * Strips `#[cfg(...test...)]` annotated items (e.g. `mod tests { ... }` or
 * test-only fns) while keeping exact line numbers via blank lines.
 */
function stripRustCfgTest(src: string): string {
  const cleaned = stripRustComments(src);
  const lines = cleaned.split("\n");
  const out = [...lines];

  let i = 0;
  while (i < lines.length) {
    if (/^\s*#\[\s*cfg\s*\(.*\btest\b.*\)\s*\]/.test(lines[i]!)) {
      // Blank attribute line(s) and the following item body.
      out[i] = "";
      let j = i + 1;
      while (j < lines.length && (/^\s*#\[/.test(lines[j]!) || /^\s*$/.test(lines[j]!))) {
        out[j] = "";
        j++;
      }
      let depth = 0;
      let sawBrace = false;
      while (j < lines.length) {
        const line = lines[j]!;
        out[j] = "";
        for (const ch of line) {
          if (ch === "{") {
            depth++;
            sawBrace = true;
          } else if (ch === "}") {
            depth--;
          }
        }
        if ((sawBrace && depth <= 0) || (!sawBrace && line.includes(";"))) {
          j++;
          break;
        }
        j++;
      }
      i = j;
      continue;
    }
    i++;
  }
  return out.join("\n");
}

function lineNumberAt(text: string, index: number): number {
  let line = 1;
  for (let i = 0; i < index && i < text.length; i++) {
    if (text[i] === "\n") line++;
  }
  return line;
}

/** Safe integer arithmetic expression evaluator (no `eval`). */
export function evalIntExpr(expr: string, env: Record<string, number> = {}): number | null {
  const tokens: string[] = [];
  const tokenRe = /\s*(0x[0-9a-fA-F_]+|0b[01_]+|0o[0-7_]+|\d[\d_]*|[A-Za-z_][A-Za-z0-9_]*|<<|>>|[+\-*/()])/gy;
  let pos = 0;
  while (pos < expr.length) {
    const ws = /\s*/y;
    ws.lastIndex = pos;
    const wm = ws.exec(expr);
    if (wm) pos += wm[0].length;
    if (pos >= expr.length) break;
    tokenRe.lastIndex = pos;
    const m = tokenRe.exec(expr);
    if (!m) return null;
    tokens.push(m[1]!);
    pos = tokenRe.lastIndex;
  }
  if (tokens.length === 0) return null;

  let idx = 0;
  const peek = () => tokens[idx];
  const consume = () => tokens[idx++];

  function parseShift(): number | null {
    let left = parseAdd();
    if (left === null) return null;
    while (peek() === "<<" || peek() === ">>") {
      const op = consume();
      const right = parseAdd();
      if (right === null) return null;
      left = op === "<<" ? left * 2 ** right : Math.trunc(left / 2 ** right);
    }
    return left;
  }

  function parseAdd(): number | null {
    let left = parseMul();
    if (left === null) return null;
    while (peek() === "+" || peek() === "-") {
      const op = consume();
      const right = parseMul();
      if (right === null) return null;
      left = op === "+" ? left + right : left - right;
    }
    return left;
  }

  function parseMul(): number | null {
    let left = parseUnary();
    if (left === null) return null;
    while (peek() === "*" || peek() === "/") {
      const op = consume();
      const right = parseUnary();
      if (right === null) return null;
      if (op === "/") {
        if (right === 0) return null;
        left = Math.trunc(left / right);
      } else {
        left = left * right;
      }
    }
    return left;
  }

  function parseUnary(): number | null {
    if (peek() === "+") {
      consume();
      return parseUnary();
    }
    if (peek() === "-") {
      consume();
      const v = parseUnary();
      return v === null ? null : -v;
    }
    return parsePrimary();
  }

  function parsePrimary(): number | null {
    const tok = consume();
    if (tok === undefined) return null;
    if (tok === "(") {
      const v = parseShift();
      if (v === null || consume() !== ")") return null;
      return v;
    }
    if (/^0x/i.test(tok)) return parseInt(tok.slice(2).replaceAll("_", ""), 16);
    if (/^0b/i.test(tok)) return parseInt(tok.slice(2).replaceAll("_", ""), 2);
    if (/^0o/i.test(tok)) return parseInt(tok.slice(2).replaceAll("_", ""), 8);
    if (/^\d/.test(tok)) return parseInt(tok.replaceAll("_", ""), 10);
    if (Object.hasOwn(env, tok)) return env[tok]!;
    return null;
  }

  const value = parseShift();
  if (value === null || idx !== tokens.length || !Number.isFinite(value)) return null;
  return value;
}

function extractStringArray(
  text: string,
  pattern: RegExp,
): { values: string[]; line: number } | null {
  const m = pattern.exec(text);
  if (!m) return null;
  const line = lineNumberAt(text, m.index);
  const body = m[1]!;
  const values: string[] = [];
  for (const sm of body.matchAll(/"([^"]+)"/g)) {
    values.push(sm[1]!);
  }
  return { values, line };
}

// ── Rule 1: CLI Action Registry <-> Implementation Parity ────────────────────

const GLOBAL_CLI_FLAGS = new Set([
  "--help",
  "-h",
  "--json",
  "--project",
  "--version",
  "--dry-run",
  "--fields",
  "--input",
  "--no-cook",
]);

function parseActionRegistryFlags(root: string): Set<string> {
  const flags = new Set<string>(GLOBAL_CLI_FLAGS);

  // Typed `*Req` struct fields in action/, codemode/, and commands/.
  const reqFiles = [
    ...walkFiles(join(root, "crates/og-cli/src/action"), ".rs"),
    ...walkFiles(join(root, "crates/og-cli/src/codemode"), ".rs"),
    ...walkFiles(join(root, "crates/og-cli/src/commands"), ".rs"),
  ].filter((p) => existsSync(p));
  for (const file of reqFiles) {
    const src = stripRustCfgTest(readFileSync(file, "utf8"));
    for (const sm of src.matchAll(/\bpub\s+struct\s+[A-Za-z0-9_]+Req\s*\{([\s\S]*?)\}/g)) {
      const body = sm[1]!;
      for (const fm of body.matchAll(
        /(?:#\[serde\([^\]]*rename\s*=\s*"([^"]+)"[^\]]*\)\][\s\S]*?)?\bpub\s+([a-z][a-z0-9_]*)\s*:/g,
      )) {
        flags.add(`--${fm[2]!.replaceAll("_", "-")}`);
        if (fm[1]) {
          const kebab = fm[1]
            .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
            .replaceAll("_", "-")
            .toLowerCase();
          flags.add(`--${kebab}`);
        }
      }
    }
  }

  return flags;
}

export function checkCliSpecAndSessionParity(root: string): string[] {
  const failures: string[] = [];
  const registryPath = join(root, "crates/og-cli/src/action/registry.rs");
  if (!existsSync(registryPath)) {
    return [`crates/og-cli/src/action/registry.rs:1: missing typed CLI action registry`];
  }

  const specFlags = parseActionRegistryFlags(root);
  if (specFlags.size <= GLOBAL_CLI_FLAGS.size) {
    failures.push(`crates/og-cli/src/action/registry.rs:1: failed to parse declared CLI options`);
    return failures;
  }

  const commandFiles = walkFiles(join(root, "crates/og-cli/src/commands"), ".rs");
  const deviceFile = join(root, "crates/og-cli/src/device.rs");
  if (existsSync(deviceFile)) commandFiles.push(deviceFile);

  const flagMatchPatterns: RegExp[] = [
    /\bSome\(\s*"(--[a-z][a-z0-9-]*)"\s*\)/g,
    /"(--[a-z][a-z0-9-]*)"\s*(?:=>|\bif\b|\|)/g,
    /\|\s*"(--[a-z][a-z0-9-]*)"/g,
    /@\s*\(\s*"(--[a-z][a-z0-9-]*)"/g,
    /(?:==|!=)\s*"(--[a-z][a-z0-9-]*)"/g,
    /\bcontains\(\s*&"(--[a-z][a-z0-9-]*)"\s*\)/g,
    /\bmatches!\([^,]+,\s*"(--[a-z][a-z0-9-]*)"/g,
  ];

  for (const file of commandFiles) {
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    const lines = cleaned.split("\n");
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i]!;
      const seenOnLine = new Set<string>();
      for (const re of flagMatchPatterns) {
        re.lastIndex = 0;
        for (const m of line.matchAll(re)) {
          const flag = m[1]!;
          if (seenOnLine.has(flag)) continue;
          seenOnLine.add(flag);
          if (!specFlags.has(flag)) {
            failures.push(
              `${rel(root, file)}:${i + 1}: CLI flag '${flag}' is parsed in implementation but not declared in crates/og-cli/src/action/registry.rs`,
            );
          }
        }
      }
    }
  }

  return failures;
}

// ── Rule 2: Platform Journal Kinds Parity (Rust <-> TS Replay) ───────────────

export function checkPlatformJournalParity(root: string): string[] {
  const failures: string[] = [];
  const platformRsPath = join(root, "crates/og-runtime/src/host/platform.rs");
  const replayTsPath = join(root, "packages/engine/src/node/replay.ts");

  if (!existsSync(platformRsPath)) {
    return [`crates/og-runtime/src/host/platform.rs:1: missing platform.rs`];
  }
  const platformSrc = stripRustCfgTest(readFileSync(platformRsPath, "utf8"));
  const rustKinds = extractStringArray(
    platformSrc,
    /\bconst\s+JOURNAL_KINDS\s*:\s*&\[\s*&str\s*\]\s*=\s*&\[([\s\S]*?)\]\s*;/,
  );
  if (!rustKinds || rustKinds.values.length === 0) {
    return [`crates/og-runtime/src/host/platform.rs:1: missing JOURNAL_KINDS`];
  }
  const validKinds = new Set(rustKinds.values);

  // Scan every journal_handed( / .handed( call across crates/og-runtime/src/**.
  const runtimeFiles = walkFiles(join(root, "crates/og-runtime/src"), ".rs");
  // journal_handed(engine, tick, "kind", ...) -> 3rd arg
  // expr.handed(tick, "kind", ...) -> 2nd arg
  const journalHandedRe = /\bjournal_handed\s*\(\s*[^,]+,\s*[^,]+,\s*"([^"]+)"/g;
  const dotHandedRe = /\.handed\s*\(\s*[^,]+,\s*"([^"]+)"/g;

  for (const file of runtimeFiles) {
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    for (const re of [journalHandedRe, dotHandedRe]) {
      re.lastIndex = 0;
      for (const m of cleaned.matchAll(re)) {
        const kind = m[1]!;
        if (!validKinds.has(kind)) {
          const line = lineNumberAt(cleaned, m.index);
          failures.push(
            `${rel(root, file)}:${line}: journal call uses unknown kind '${kind}' not listed in JOURNAL_KINDS (crates/og-runtime/src/host/platform.rs:${rustKinds.line})`,
          );
        }
      }
    }
  }

  // Inspect packages/engine/src/node/replay.ts.
  if (!existsSync(replayTsPath)) {
    failures.push(`packages/engine/src/node/replay.ts:1: missing replay.ts`);
    return failures;
  }
  const replaySrc = readFileSync(replayTsPath, "utf8");

  const tsKinds = extractStringArray(
    replaySrc,
    /\bconst\s+JOURNAL_KINDS\s*=\s*\[([\s\S]*?)\](?:\s+as\s+const)?\s*;/,
  );
  if (tsKinds) {
    const tsSet = new Set(tsKinds.values);
    for (const k of validKinds) {
      if (!tsSet.has(k)) {
        failures.push(
          `packages/engine/src/node/replay.ts:${tsKinds.line}: JOURNAL_KINDS missing '${k}' from Rust platform.rs`,
        );
      }
    }
    for (const k of tsSet) {
      if (!validKinds.has(k)) {
        failures.push(
          `packages/engine/src/node/replay.ts:${tsKinds.line}: JOURNAL_KINDS has unknown kind '${k}' absent from Rust platform.rs`,
        );
      }
    }
  }

  // Extract switch body inside deliverHanded (or fallback to any switch on e.kind).
  const fnMatch = /\bfunction\s+deliverHanded\b[\s\S]*?\bswitch\s*\([^)]*\)\s*\{/.exec(replaySrc);
  if (!fnMatch) {
    failures.push(
      `packages/engine/src/node/replay.ts:1: missing deliverHanded switch dispatching JOURNAL_KINDS`,
    );
    return failures;
  }
  const switchStart = fnMatch.index + fnMatch[0].length - 1;
  let depth = 0;
  let switchEnd = -1;
  for (let i = switchStart; i < replaySrc.length; i++) {
    if (replaySrc[i] === "{") depth++;
    else if (replaySrc[i] === "}") {
      depth--;
      if (depth === 0) {
        switchEnd = i;
        break;
      }
    }
  }
  if (switchEnd < 0) {
    failures.push(
      `packages/engine/src/node/replay.ts:${lineNumberAt(replaySrc, switchStart)}: unterminated deliverHanded switch`,
    );
    return failures;
  }

  const switchBody = replaySrc.slice(switchStart + 1, switchEnd);
  const switchLine = lineNumberAt(replaySrc, switchStart);
  const handledCases = new Set<string>();
  for (const m of switchBody.matchAll(/\bcase\s+"([^"]+)"\s*:/g)) {
    handledCases.add(m[1]!);
  }
  for (const k of validKinds) {
    if (!handledCases.has(k)) {
      failures.push(
        `packages/engine/src/node/replay.ts:${switchLine}: deliverHanded does not handle platform journal kind '${k}'`,
      );
    }
  }
  for (const k of handledCases) {
    if (!validKinds.has(k)) {
      failures.push(
        `packages/engine/src/node/replay.ts:${switchLine}: deliverHanded handles unknown platform journal kind '${k}'`,
      );
    }
  }

  const defaultMatch = /\bdefault\s*:([\s\S]*)$/.exec(switchBody);
  if (!defaultMatch) {
    failures.push(
      `packages/engine/src/node/replay.ts:${switchLine}: deliverHanded switch must have a default branch that throws on unknown kind`,
    );
  } else {
    const defaultBody = defaultMatch[1]!;
    const defaultLine = lineNumberAt(replaySrc, switchStart + 1 + defaultMatch.index);
    if (!/\bthrow\b/.test(defaultBody)) {
      failures.push(
        `packages/engine/src/node/replay.ts:${defaultLine}: deliverHanded default branch must throw on unknown journal kind`,
      );
    }
    if (/\bog_platform_notify\b/.test(defaultBody)) {
      failures.push(
        `packages/engine/src/node/replay.ts:${defaultLine}: deliverHanded default branch must not fall back to og_platform_notify`,
      );
    }
  }

  return failures;
}

// ── Rule 3: Cross-Language Protocol Constants Parity ─────────────────────────

export function checkProtocolConstantsParity(root: string): string[] {
  const failures: string[] = [];
  const sharedDir = join(root, "crates/og-shared/src");
  const tsSharedPath = join(root, "packages/engine/src/web/worker/shared.ts");

  // Locate MAX_MESSAGE in crates/og-shared/src/**.
  let maxMessageVal: number | null = null;
  let maxMessageLoc = "";
  for (const file of walkFiles(sharedDir, ".rs")) {
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    const m = /\bpub\s+const\s+MAX_MESSAGE\s*:\s*usize\s*=\s*([^;]+);/.exec(cleaned);
    if (m) {
      maxMessageLoc = `${rel(root, file)}:${lineNumberAt(cleaned, m.index)}`;
      maxMessageVal = evalIntExpr(m[1]!);
      break;
    }
  }
  if (maxMessageVal === null) {
    failures.push(`crates/og-shared/src:1: could not parse pub const MAX_MESSAGE: usize`);
  }

  // Locate WebTransport stream frame limit in crates/og-shared/src/wt.rs.
  const wtPath = join(root, "crates/og-shared/src/wt.rs");
  let rustFrameLimit: number | null = null;
  let rustFrameLoc = "crates/og-shared/src/wt.rs:1";
  if (!existsSync(wtPath)) {
    failures.push(`crates/og-shared/src/wt.rs:1: missing wt.rs`);
  } else if (maxMessageVal !== null) {
    const wtCleaned = stripRustCfgTest(readFileSync(wtPath, "utf8"));
    const m = /\bif\s+len\s*>\s*([^{]+)\{/.exec(wtCleaned);
    if (!m) {
      failures.push(`crates/og-shared/src/wt.rs:1: could not locate WebTransport frame cap (if len > ...)`);
    } else {
      rustFrameLoc = `crates/og-shared/src/wt.rs:${lineNumberAt(wtCleaned, m.index)}`;
      rustFrameLimit = evalIntExpr(m[1]!, { MAX_MESSAGE: maxMessageVal });
      if (rustFrameLimit === null) {
        failures.push(`${rustFrameLoc}: could not evaluate WebTransport frame cap expression '${m[1]!.trim()}'`);
      }
    }
  }

  // Locate MAX_FRAME in packages/engine/src/web/worker/shared.ts.
  let tsFrameLimit: number | null = null;
  let tsFrameLoc = "packages/engine/src/web/worker/shared.ts:1";
  if (!existsSync(tsSharedPath)) {
    failures.push(`packages/engine/src/web/worker/shared.ts:1: missing worker/shared.ts`);
  } else {
    const tsSrc = readFileSync(tsSharedPath, "utf8");
    const m = /\bconst\s+MAX_FRAME\s*(?::\s*number\s*)?=\s*([^;]+);/.exec(tsSrc);
    if (!m) {
      failures.push(`packages/engine/src/web/worker/shared.ts:1: could not parse MAX_FRAME`);
    } else {
      tsFrameLoc = `packages/engine/src/web/worker/shared.ts:${lineNumberAt(tsSrc, m.index)}`;
      tsFrameLimit = evalIntExpr(m[1]!);
      if (tsFrameLimit === null) {
        failures.push(`${tsFrameLoc}: could not evaluate MAX_FRAME expression '${m[1]!.trim()}'`);
      }
    }
  }

  if (rustFrameLimit !== null && tsFrameLimit !== null) {
    if (rustFrameLimit !== tsFrameLimit) {
      failures.push(
        `${tsFrameLoc}: MAX_FRAME (${tsFrameLimit}) does not match Rust WebTransport frame cap (${rustFrameLimit} at ${rustFrameLoc}, MAX_MESSAGE=${maxMessageVal} at ${maxMessageLoc})`,
      );
    } else if (rustFrameLimit !== 65536) {
      failures.push(
        `${rustFrameLoc}: WebTransport frame cap is ${rustFrameLimit}, expected 65536 (4 * 16 KiB)`,
      );
    }
  }

  return failures;
}

// ── Rule 4: Runtime `og.load.*` <-> Bundle-Release Registry Completeness ─────

export function checkAssetLoadersBijection(root: string): string[] {
  const failures: string[] = [];
  const runtimeDir = join(root, "crates/og-runtime/src");
  const releasePath = join(root, "crates/og-runtime/src/world/assets/release.rs");

  if (!existsSync(releasePath)) {
    return [`crates/og-runtime/src/world/assets/release.rs:1: missing release.rs`];
  }

  // 1. Scan all `pub fn og_load_<name>` definitions across crates/og-runtime/src/**.
  const definedLoaders = new Map<string, string>();
  for (const file of walkFiles(runtimeDir, ".rs")) {
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    for (const m of cleaned.matchAll(/\bpub\s+fn\s+(og_load_[a-z0-9_]+)\b/g)) {
      const name = m[1]!;
      definedLoaders.set(name, `${rel(root, file)}:${lineNumberAt(cleaned, m.index)}`);
    }
  }

  // 2. Parse ASSET_LOADERS from release.rs.
  const releaseCleaned = stripRustCfgTest(readFileSync(releasePath, "utf8"));
  const arrMatch = /\bconst\s+ASSET_LOADERS\s*:\s*&\[\s*\(\s*&str\s*,\s*&str\s*\)\s*\]\s*=\s*&\[([\s\S]*?)\]\s*;/.exec(
    releaseCleaned,
  );
  if (!arrMatch) {
    return [`crates/og-runtime/src/world/assets/release.rs:1: missing ASSET_LOADERS registry`];
  }

  const bodyStart = arrMatch.index + arrMatch[0].lastIndexOf("&[") + 2;
  const body = arrMatch[1]!;
  const registeredLoaders = new Map<string, number>();

  for (const m of body.matchAll(/\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,?\s*\)/g)) {
    const name = m[1]!;
    const policy = m[2]!;
    const line = lineNumberAt(releaseCleaned, bodyStart + m.index);
    if (registeredLoaders.has(name)) {
      failures.push(
        `crates/og-runtime/src/world/assets/release.rs:${line}: duplicate ASSET_LOADERS entry '${name}'`,
      );
    }
    registeredLoaders.set(name, line);
    if (policy !== "bundle" && !policy.startsWith("static:")) {
      failures.push(
        `crates/og-runtime/src/world/assets/release.rs:${line}: ASSET_LOADERS entry '${name}' has invalid policy '${policy}' (must be "bundle" or "static:<reason>")`,
      );
    }
  }

  for (const [name, loc] of definedLoaders) {
    if (!registeredLoaders.has(name)) {
      failures.push(
        `${loc}: pub fn ${name} is not registered in ASSET_LOADERS (crates/og-runtime/src/world/assets/release.rs)`,
      );
    }
  }
  for (const [name, line] of registeredLoaders) {
    if (!definedLoaders.has(name)) {
      failures.push(
        `crates/og-runtime/src/world/assets/release.rs:${line}: stale ASSET_LOADERS entry '${name}' has no pub fn ${name} in crates/og-runtime/src`,
      );
    }
  }

  return failures;
}

// ── Rule 5: Single-Owner Mechanism Guards ────────────────────────────────────

export function checkSingleOwnerMechanisms(root: string): string[] {
  const failures: string[] = [];

  // 5a. Direct IdFrame `.depth[` indexing forbidden in crates/og-runtime/src/author/
  //     (only clearing to `EMPTY_DEPTH` is permitted; occlusion checks must use `IdFrame::occluded_by_other`).
  for (const file of walkFiles(join(root, "crates/og-runtime/src/author"), ".rs")) {
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    const lines = cleaned.split("\n");
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i]!;
      if (/\.depth\s*\[/.test(line)) {
        const clearsToEmpty = /\.depth\s*\[[^\]]+\]\s*=\s*[^;]*\bEMPTY_DEPTH\b/.test(line);
        if (!clearsToEmpty) {
          failures.push(
            `${rel(root, file)}:${i + 1}: direct IdFrame .depth[...] access is forbidden in author/; use IdFrame::occluded_by_other or IdFrame::EMPTY_DEPTH`,
          );
        }
      }
    }
  }

  // 5b. `.two_channel()` normal-encoding checks forbidden in crates/og-render/src/renderer/uploads/
  //     (must use NormalEncoding::of).
  for (const file of walkFiles(join(root, "crates/og-render/src/renderer/uploads"), ".rs")) {
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    const lines = cleaned.split("\n");
    for (let i = 0; i < lines.length; i++) {
      if (/\.two_channel\s*\(/.test(lines[i]!)) {
        failures.push(
          `${rel(root, file)}:${i + 1}: .two_channel() check is forbidden in renderer/uploads/; use material::NormalEncoding::of`,
        );
      }
    }
  }

  // 5c. Deleted duplicate helpers cannot be reintroduced in og-tilemap and og-shape.
  for (const file of walkFiles(join(root, "crates/og-tilemap/src"), ".rs")) {
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    const lines = cleaned.split("\n");
    for (let i = 0; i < lines.length; i++) {
      const m = /\bfn\s+(map_regions|map_colliders|collision_rects)\b/.exec(lines[i]!);
      if (m) {
        failures.push(
          `${rel(root, file)}:${i + 1}: deleted duplicate tilemap helper 'fn ${m[1]}' must not be reintroduced`,
        );
      }
    }
  }
  for (const dir of ["crates/og-shape/src", "crates/og-shape-tools/src"]) {
    for (const file of walkFiles(join(root, dir), ".rs")) {
      const relPath = rel(root, file);
      const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
      const lines = cleaned.split("\n");
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i]!;
        if (/\bCREASE_DEGREES\b/.test(line)) {
          failures.push(
            `${relPath}:${i + 1}: deleted duplicate constant 'CREASE_DEGREES' must not be reintroduced (use surface::CREASE)`,
          );
        }
        if (relPath !== "crates/og-shape-tools/src/surface.rs" && /\bfn\s+corner_normals\b/.test(line)) {
          failures.push(
            `${relPath}:${i + 1}: duplicate 'fn corner_normals' outside og-shape-tools/src/surface.rs must not be reintroduced`,
          );
        }
      }
    }
  }

  // 5c-2. Single-owner algorithm & dead-module guards across crates/:
  //   - Deleted dead net modules (`ognt.rs`, `rollback_ring.rs`) cannot return.
  //   - Inline `fn base64(` belongs only in `crates/og-core/src/base64.rs`.
  //   - Resampler math `fn sin_pi` / `fn bessel_i0` belongs only in `crates/og-audio/src/resample.rs`.
  //   - Marching-tets `const KUHN_TETS` / `fn smin` belongs only in `crates/og-core/src/marching_tets.rs`.
  //   - Hand-rolled `struct SpscRing` is forbidden in `crates/og-audio/src/` (use `rtrb`).
  for (const deadFile of [
    "crates/og-net/src/protocol/ognt.rs",
    "crates/og-net/src/rollback_ring.rs",
  ]) {
    if (existsSync(join(root, deadFile))) {
      failures.push(`${deadFile}: deleted unwired net module must not be reintroduced`);
    }
  }
  for (const file of walkFiles(join(root, "crates"), ".rs")) {
    const relPath = rel(root, file);
    if (!relPath.includes("/src/")) continue;
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    const lines = cleaned.split("\n");
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i]!;
      if (relPath !== "crates/og-core/src/base64.rs" && /\bfn\s+base64\s*\(/.test(line)) {
        failures.push(
          `${relPath}:${i + 1}: inline 'fn base64(' outside og-core/src/base64.rs is forbidden (use og_core::base64)`,
        );
      }
      if (relPath !== "crates/og-audio/src/resample.rs") {
        const rm = /\bfn\s+(sin_pi|bessel_i0)\b/.exec(line);
        if (rm) {
          failures.push(
            `${relPath}:${i + 1}: duplicate resampler math 'fn ${rm[1]}' outside og-audio/src/resample.rs is forbidden`,
          );
        }
      }
      if (relPath !== "crates/og-core/src/marching_tets.rs") {
        if (/\bconst\s+KUHN_TETS\b/.test(line)) {
          failures.push(
            `${relPath}:${i + 1}: duplicate 'const KUHN_TETS' outside og-core/src/marching_tets.rs is forbidden`,
          );
        }
        if (/\bfn\s+smin\b/.test(line)) {
          failures.push(
            `${relPath}:${i + 1}: duplicate 'fn smin' outside og-core/src/marching_tets.rs is forbidden`,
          );
        }
      }
      if (relPath.startsWith("crates/og-audio/src/") && /\bstruct\s+SpscRing\b/.test(line)) {
        failures.push(
          `${relPath}:${i + 1}: hand-rolled 'struct SpscRing' is forbidden in og-audio (use rtrb)`,
        );
      }
      if (relPath !== "crates/og-core/src/hash.rs" && /\bfn\s+splitmix64\s*\(/.test(line)) {
        failures.push(
          `${relPath}:${i + 1}: duplicate 'fn splitmix64(' outside og-core/src/hash.rs is forbidden (use og_core::hash::splitmix64)`,
        );
      }
      if (
        relPath !== "crates/og-core/src/bvh.rs" &&
        relPath !== "crates/og-shape/src/mesh/tree.rs" &&
        /\bfn\s+closest_on_triangle\s*\(/.test(line)
      ) {
        failures.push(
          `${relPath}:${i + 1}: duplicate 'fn closest_on_triangle(' outside canonical owners (og-core/src/bvh.rs, og-shape/src/mesh/tree.rs) is forbidden`,
        );
      }
    }
  }

  // 5d. `.to_json()` in crates/og-runtime/src/host/platform/ forbidden outside `fn dump(`.
  const platformDirFiles = walkFiles(join(root, "crates/og-runtime/src/host/platform"), ".rs");
  const platformRootFile = join(root, "crates/og-runtime/src/host/platform.rs");
  if (existsSync(platformRootFile)) platformDirFiles.push(platformRootFile);

  for (const file of platformDirFiles) {
    const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
    const lines = cleaned.split("\n");
    let inDump = false;
    let dumpBraceDepth = 0;
    let dumpSawBrace = false;

    for (let i = 0; i < lines.length; i++) {
      const line = lines[i]!;
      if (!inDump && /\bfn\s+dump\s*\(/.test(line)) {
        inDump = true;
        dumpBraceDepth = 0;
        dumpSawBrace = false;
      }
      if (!inDump && /\.to_json\s*\(/.test(line)) {
        failures.push(
          `${rel(root, file)}:${i + 1}: .to_json() is forbidden in host/platform outside dump() (preserve lossless WireValue)`,
        );
      }
      if (inDump) {
        for (const ch of line) {
          if (ch === "{") {
            dumpBraceDepth++;
            dumpSawBrace = true;
          } else if (ch === "}") {
            dumpBraceDepth--;
          }
        }
        if (dumpSawBrace && dumpBraceDepth <= 0) {
          inDump = false;
        }
      }
    }
  }

  // 5e. crates/og-ecs/src/state.rs trailer tag-order check must use assert!, never debug_assert!.
  const ecsStatePath = join(root, "crates/og-ecs/src/state.rs");
  if (!existsSync(ecsStatePath)) {
    failures.push(`crates/og-ecs/src/state.rs:1: missing og-ecs state.rs`);
  } else {
    const cleaned = stripRustCfgTest(readFileSync(ecsStatePath, "utf8"));
    const lines = cleaned.split("\n");
    for (let i = 0; i < lines.length; i++) {
      if (/\bdebug_assert(?:_eq|_ne)?!/.test(lines[i]!)) {
        failures.push(
          `crates/og-ecs/src/state.rs:${i + 1}: trailer tag-order invariant must use assert!, never debug_assert!`,
        );
      }
    }
    const writeHeader = /\bpub\s+fn\s+write\s*\([^{]*\{/.exec(cleaned);
    let writeBody: string | null = null;
    if (writeHeader) {
      let depth = 0;
      const start = writeHeader.index + writeHeader[0].length - 1;
      for (let i = start; i < cleaned.length; i++) {
        if (cleaned[i] === "{") depth++;
        else if (cleaned[i] === "}") {
          depth--;
          if (depth === 0) {
            writeBody = cleaned.slice(start, i + 1);
            break;
          }
        }
      }
    }
    if (!writeBody || !/\bassert!\s*\(/.test(writeBody)) {
      failures.push(
        `crates/og-ecs/src/state.rs:${writeHeader ? lineNumberAt(cleaned, writeHeader.index) : 1}: trailer::write must enforce ascending tag order with assert!`,
      );
    }
  }

  return failures;
}

// ── Rule 6: Anti-Shim / Anti-Backward-Compat Guard ───────────────────────────

function collectProductionSources(root: string): string[] {
  const files: string[] = [];

  const cratesDir = join(root, "crates");
  if (existsSync(cratesDir)) {
    for (const entry of readdirSync(cratesDir, { withFileTypes: true })) {
      if (!entry.isDirectory()) continue;
      files.push(...walkFiles(join(cratesDir, entry.name, "src"), ".rs"));
    }
  }

  const packagesDir = join(root, "packages");
  if (existsSync(packagesDir)) {
    for (const entry of readdirSync(packagesDir, { withFileTypes: true })) {
      if (!entry.isDirectory() || entry.name === "knowledge") continue;
      const pkgDir = join(packagesDir, entry.name);
      files.push(...walkFiles(join(pkgDir, "src"), ".ts"));
      files.push(...walkFiles(join(pkgDir, "src"), ".tsx"));
      if (entry.name === "create") {
        files.push(...walkFiles(join(pkgDir, "bin"), ".ts"));
      } else if (entry.name === "launcher") {
        files.push(...walkFiles(pkgDir, ".ts"));
      }
    }
  }

  return files
    .filter((f) => {
      const r = rel(root, f);
      if (r.includes("/tests/") || r.includes("/third_party/")) return false;
      if (r.endsWith(".d.ts") || /\.generated\.[^.]+$/.test(r)) return false;
      return true;
    })
    .sort();
}

export function checkAntiShim(root: string): string[] {
  const failures: string[] = [];
  const deprecatedRe = /#\s*\[\s*deprecated\b/;
  const shimMarkerRe = /(backward_compat|backwards_compat|compat_shim|legacy_fallback)/i;

  for (const file of collectProductionSources(root)) {
    const relPath = rel(root, file);
    const lines = readFileSync(file, "utf8").split("\n");
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i]!;
      if (relPath.endsWith(".rs") && deprecatedRe.test(line)) {
        failures.push(
          `${relPath}:${i + 1}: #[deprecated] attribute is forbidden (no backward-compatibility shims)`,
        );
      }
      const m = shimMarkerRe.exec(line);
      if (m) {
        failures.push(
          `${relPath}:${i + 1}: backward-compatibility shim marker '${m[1]}' is forbidden`,
        );
      }
    }
  }

  return failures;
}

// ── Rule 7: Platform Neutrality Guard (AGENTS.md §Ownership) ─────────────────

export function checkPlatformNeutrality(root: string): string[] {
  const failures: string[] = [];
  const forbiddenRe = /\b(OriginGame|Origin Point|HOST_EXTENSIONS|macrunner|studio-win|gcp-l4)\b/;

  const files = collectProductionSources(root);
  const shadersDir = join(root, "crates/og-render-data/shaders");
  if (existsSync(shadersDir)) {
    files.push(...walkFiles(shadersDir, ".wgsl"));
  }
  files.sort();

  for (const file of files) {
    const relPath = rel(root, file);
    const lines = readFileSync(file, "utf8").split("\n");
    for (let i = 0; i < lines.length; i++) {
      const m = forbiddenRe.exec(lines[i]!);
      if (m) {
        failures.push(
          `${relPath}:${i + 1}: platform/runner identifier '${m[1]}' is forbidden in engine sources (AGENTS.md §Ownership)`,
        );
      }
    }
  }

  return failures;
}

// ── Rule 8: UI Binary Wire Codec Parity (Rust ops_codec.rs <-> TS ui-sync.ts) ─

function parseTsCodeMap(src: string, constName: string): Map<string, number> | null {
  const re = new RegExp(`\\bconst\\s+${constName}\\b[^=]*=\\s*\\{([\\s\\S]*?)\\}\\s*;`);
  const m = re.exec(src);
  if (!m) return null;
  const out = new Map<string, number>();
  for (const entry of m[1]!.matchAll(/([A-Za-z0-9_]+)\s*:\s*(\d+)/g)) {
    out.set(entry[1]!, Number(entry[2]!));
  }
  return out;
}

function parseRustEnumDiscriminants(src: string, enumName: string): Map<string, number> | null {
  const re = new RegExp(`\\bpub\\s+enum\\s+${enumName}\\s*\\{([\\s\\S]*?)\\}`);
  const m = re.exec(src);
  if (!m) return null;
  const out = new Map<string, number>();
  for (const entry of m[1]!.matchAll(/([A-Za-z0-9_]+)\s*=\s*(\d+)/g)) {
    out.set(entry[1]!, Number(entry[2]!));
  }
  return out;
}

function parseRustMatchToU8(src: string, fnName: string, enumPrefix: string): Map<string, number> | null {
  const re = new RegExp(`\\bfn\\s+${fnName}\\b[\\s\\S]*?match\\s+[^{]+\\{([\\s\\S]*?)\\}`);
  const m = re.exec(src);
  if (!m) return null;
  const out = new Map<string, number>();
  const armRe = new RegExp(`${enumPrefix}::([A-Za-z0-9_]+)\\s*=>\\s*(\\d+)`, "g");
  for (const entry of m[1]!.matchAll(armRe)) {
    const pascal = entry[1]!;
    const camel = pascal[0]!.toLowerCase() + pascal.slice(1);
    out.set(camel, Number(entry[2]!));
  }
  return out;
}

function parseRustVariantPropNames(
  src: string,
  anchorRe: RegExp,
  variantPrefix: string,
): Map<string, string> | null {
  const m = anchorRe.exec(src);
  if (!m) return null;
  const out = new Map<string, string>();
  const armRe = new RegExp(`${variantPrefix}::([A-Za-z0-9_]+)\\s*=>\\s*"([^"]+)"`, "g");
  for (const entry of m[1]!.matchAll(armRe)) {
    out.set(entry[1]!, entry[2]!);
  }
  return out;
}

function compareCodeMaps(
  table: string,
  rustMap: Map<string, number>,
  tsMap: Map<string, number>,
  failures: string[],
): void {
  for (const [key, rustCode] of rustMap) {
    if (!tsMap.has(key)) {
      failures.push(
        `packages/engine/src/runtime/ui-sync.ts: ${table} missing '${key}: ${rustCode}' from crates/og-ui/src/ops_codec.rs`,
      );
    } else if (tsMap.get(key) !== rustCode) {
      failures.push(
        `packages/engine/src/runtime/ui-sync.ts: ${table}['${key}'] is ${tsMap.get(key)}, expected ${rustCode} from crates/og-ui/src/ops_codec.rs`,
      );
    }
  }
  for (const [key, tsCode] of tsMap) {
    if (!rustMap.has(key)) {
      failures.push(
        `packages/engine/src/runtime/ui-sync.ts: ${table} has extra '${key}: ${tsCode}' absent from crates/og-ui/src/ops_codec.rs`,
      );
    }
  }
}

export function checkUiWireCodecParity(root: string): string[] {
  const failures: string[] = [];
  const rustPath = join(root, "crates/og-ui/src/ops_codec.rs");
  const tsPath = join(root, "packages/engine/src/runtime/ui-sync.ts");
  if (!existsSync(rustPath)) {
    return [`crates/og-ui/src/ops_codec.rs:1: missing ops_codec.rs`];
  }
  if (!existsSync(tsPath)) {
    return [`packages/engine/src/runtime/ui-sync.ts:1: missing ui-sync.ts`];
  }

  const rustSrc = stripRustCfgTest(readFileSync(rustPath, "utf8"));
  const tsSrc = readFileSync(tsPath, "utf8");

  const rustTags = parseRustMatchToU8(rustSrc, "tag_to_u8", "UiHostTag");
  const tsTags = parseTsCodeMap(tsSrc, "TAG_CODE");
  if (!rustTags || !tsTags || rustTags.size === 0) {
    failures.push(`crates/og-ui/src/ops_codec.rs: failed to parse tag_to_u8 / TAG_CODE`);
  } else {
    compareCodeMaps("TAG_CODE", rustTags, tsTags, failures);
  }

  const rustEvents = parseRustMatchToU8(rustSrc, "event_to_u8", "UiEventKind");
  const tsEvents = parseTsCodeMap(tsSrc, "EVENT_CODE");
  if (!rustEvents || !tsEvents || rustEvents.size === 0) {
    failures.push(`crates/og-ui/src/ops_codec.rs: failed to parse event_to_u8 / EVENT_CODE`);
  } else {
    compareCodeMaps("EVENT_CODE", rustEvents, tsEvents, failures);
  }

  const scalarVariants = parseRustEnumDiscriminants(rustSrc, "ScalarProp");
  const scalarNames = parseRustVariantPropNames(
    rustSrc,
    /PatchOp::SetScalar\s*\{[^}]*\}\s*=>\s*\{\s*let\s+name\s*=\s*match\s+prop\s*\{([\s\S]*?)\};/,
    "ScalarProp",
  );
  const tsScalars = parseTsCodeMap(tsSrc, "SCALAR_PROP_CODE");
  if (!scalarVariants || !scalarNames || !tsScalars || scalarVariants.size === 0) {
    failures.push(`crates/og-ui/src/ops_codec.rs: failed to parse ScalarProp / SCALAR_PROP_CODE`);
  } else {
    const rustScalars = new Map<string, number>();
    for (const [variant, code] of scalarVariants) {
      const propName = scalarNames.get(variant);
      if (!propName) {
        failures.push(`crates/og-ui/src/ops_codec.rs: ScalarProp::${variant} missing in to_wire_op`);
      } else {
        rustScalars.set(propName, code);
      }
    }
    compareCodeMaps("SCALAR_PROP_CODE", rustScalars, tsScalars, failures);
  }

  const boolVariants = parseRustEnumDiscriminants(rustSrc, "BoolProp");
  const boolNames = parseRustVariantPropNames(
    rustSrc,
    /\bpub\s+fn\s+prop_name\b[\s\S]*?match\s+self\s*\{([\s\S]*?)\}/,
    "Self",
  );
  const tsBools = parseTsCodeMap(tsSrc, "BOOL_PROP_CODE");
  if (!boolVariants || !boolNames || !tsBools || boolVariants.size === 0) {
    failures.push(`crates/og-ui/src/ops_codec.rs: failed to parse BoolProp / BOOL_PROP_CODE`);
  } else {
    const rustBools = new Map<string, number>();
    for (const [variant, code] of boolVariants) {
      const propName = boolNames.get(variant);
      if (!propName) {
        failures.push(`crates/og-ui/src/ops_codec.rs: BoolProp::${variant} missing in prop_name`);
      } else {
        rustBools.set(propName, code);
      }
    }
    compareCodeMaps("BOOL_PROP_CODE", rustBools, tsBools, failures);
  }

  return failures;
}

// ── Rule 9: Simulation Determinism Firewall (TS systems never read viewport) ─

export function checkSimDeterminismFirewall(root: string): string[] {
  const failures: string[] = [];
  const systemsDir = join(root, "packages/engine/src/systems");
  if (!existsSync(systemsDir)) return failures;
  for (const file of walkFiles(systemsDir, ".ts")) {
    const relPath = rel(root, file);
    const lines = readFileSync(file, "utf8").split("\n");
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i]!;
      if (/^\s*\/\//.test(line)) continue;
      if (/\bui\.viewport\s*\(/.test(line)) {
        failures.push(
          `${relPath}:${i + 1}: simulation system reads host ui.viewport() (AGENTS.md §Architecture: rendering never feeds back into simulation)`,
        );
      }
    }
  }
  return failures;
}

// ── Rule 10: No Mutilated Comments ("the former test sample") ───────────────

export function checkNoMutilatedComments(root: string): string[] {
  const failures: string[] = [];
  const exts = [".rs", ".ts", ".tsx", ".wgsl"];
  for (const dirName of ["crates", "packages"]) {
    const dir = join(root, dirName);
    if (!existsSync(dir)) continue;
    for (const ext of exts) {
      for (const file of walkFiles(dir, ext)) {
        const relPath = rel(root, file);
        const lines = readFileSync(file, "utf8").split("\n");
        for (let i = 0; i < lines.length; i++) {
          if (lines[i]!.includes("the former test sample")) {
            failures.push(`${relPath}:${i + 1}: mutilated comment residue ("the former test sample")`);
          }
        }
      }
    }
  }
  return failures;
}

// ── Rule 11: No Cross-Crate `#[path = "../.../src/..."]` or Build Script Hacks

export function checkNoCrossCratePathHacks(root: string): string[] {
  const failures: string[] = [];
  const cratesDir = join(root, "crates");
  if (!existsSync(cratesDir)) return failures;

  for (const entry of readdirSync(cratesDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const crateDir = join(cratesDir, entry.name);

    const srcDir = join(crateDir, "src");
    for (const file of walkFiles(srcDir, ".rs")) {
      const cleaned = stripRustCfgTest(readFileSync(file, "utf8"));
      const relPath = rel(root, file);
      const lines = cleaned.split("\n");
      for (let i = 0; i < lines.length; i++) {
        if (/#\[\s*path\s*=\s*"[^"]*\.\.\/[^"]*\/src\//.test(lines[i]!)) {
          failures.push(`${relPath}:${i + 1}: cross-crate #[path = ".../src/..."] reach-in; depend on the owning crate instead`);
        }
      }
    }

    const buildRs = join(crateDir, "build.rs");
    if (existsSync(buildRs)) {
      const cleaned = stripRustComments(readFileSync(buildRs, "utf8"));
      const relPath = rel(root, buildRs);
      const lines = cleaned.split("\n");
      for (let i = 0; i < lines.length; i++) {
        if (/\.\.\/og-[A-Za-z0-9_-]+\/(?:src|shaders)\b/.test(lines[i]!)) {
          failures.push(`${relPath}:${i + 1}: build.rs reaches into sibling crate src/ or shaders/; own assets in this crate`);
        }
      }
    }
  }
  return failures;
}

// ── Rule 12: Web Host Never Imports Node Modules ─────────────────────────────

export function checkWebNoNodeImports(root: string): string[] {
  const failures: string[] = [];
  const webDir = join(root, "packages/engine/src/web");
  if (!existsSync(webDir)) return failures;

  for (const ext of [".ts", ".tsx"]) {
    for (const file of walkFiles(webDir, ext)) {
      const relPath = rel(root, file);
      const lines = readFileSync(file, "utf8").split("\n");
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i]!;
        if (/^\s*\/\//.test(line)) continue;
        if (/(?:\bfrom\s+|\bimport\s*\(\s*)["'][^"']*\/node\//.test(line)) {
          failures.push(`${relPath}:${i + 1}: web module imports from src/node/; move shared code to src/runtime/`);
        }
      }
    }
  }
  return failures;
}

// ── Rule 13: Shell Carries Zero Backward-Compat Shims ────────────────────────

export function checkShellNoCompatShims(root: string): string[] {
  const failures: string[] = [];
  const shellDir = join(root, "packages/engine/shell");
  if (!existsSync(shellDir)) return failures;

  for (const ext of [".ts", ".tsx"]) {
    for (const file of walkFiles(shellDir, ext)) {
      const relPath = rel(root, file);
      const lines = readFileSync(file, "utf8").split("\n");
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i]!;
        if (line.includes("older Player") || /\bsavedStore\b/.test(line)) {
          failures.push(`${relPath}:${i + 1}: removed backward-compat shell shim reintroduced`);
        }
      }
    }
  }
  return failures;
}

// ── Entrypoint ───────────────────────────────────────────────────────────────

export function checkAll(root = process.cwd()): { failures: string[]; summary: string } {
  const checks: [string, () => string[]][] = [
    ["cli-spec-session", () => checkCliSpecAndSessionParity(root)],
    ["platform-journal", () => checkPlatformJournalParity(root)],
    ["protocol-constants", () => checkProtocolConstantsParity(root)],
    ["asset-loaders", () => checkAssetLoadersBijection(root)],
    ["single-owner", () => checkSingleOwnerMechanisms(root)],
    ["anti-shim", () => checkAntiShim(root)],
    ["platform-neutrality", () => checkPlatformNeutrality(root)],
    ["ui-wire-codec", () => checkUiWireCodecParity(root)],
    ["sim-determinism-firewall", () => checkSimDeterminismFirewall(root)],
    ["no-mutilated-comments", () => checkNoMutilatedComments(root)],
    ["no-cross-crate-path-hacks", () => checkNoCrossCratePathHacks(root)],
    ["web-no-node-imports", () => checkWebNoNodeImports(root)],
    ["shell-no-compat-shims", () => checkShellNoCompatShims(root)],
  ];
  const failures: string[] = [];
  for (const [name, fn] of checks) {
    for (const msg of fn()) {
      failures.push(`[${name}] ${msg}`);
    }
  }
  return {
    failures,
    summary: `single-source: ok (${checks.length} structural invariants checked)`,
  };
}

if (import.meta.main) {
  const { failures, summary } = checkAll(process.cwd());
  if (failures.length > 0) {
    for (const f of failures) console.error(`single-source: ${f}`);
    process.exit(1);
  }
  console.log(summary);
}
