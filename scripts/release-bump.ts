// The one version of the five packages, written everywhere it occurs or
// checked equal everywhere.
//
//   bun scripts/release-bump.ts --next      print the version selected from unreleased changes
//   bun scripts/release-bump.ts             collect commits and write that version everywhere
//   bun scripts/release-bump.ts --check     exit 1 naming every occurrence that differs from packages/engine's, every
//                                           tracked og-project.json that is no occurrence, and every minimum engine above
//                                           it (extension.json minEngine, a vfx pack's assets.json engine.version, a
//                                           scripts/ generator's minEngine)
//   bun scripts/release-bump.ts --print     print the current version
//
// What carries the version: the three package.json of packages/ (and
// @origingame/engine's optionalDependencies on its platform packages), the
// scaffold's origin-engine.json (engine.version and template.version), every
// project's og-project.json engine and `"@origingame/engine": "<v>"` dependency
// (templates/, showcase/, the fixtures of tests/, scripts/ and crates/, and the benches),
// and the workspace
// crates' Cargo.toml (og --version prints og-cli's). Cargo.lock
// follows through `cargo update --workspace --offline`, run by release.sh.
//
// packages/engine/changelog.json (the platform contract): collect commits since
// its last committed checkpoint, append to preserved `unreleased`, then move
// that entry into `versions`, dated today (UTC). Every release bumps patch,
// breaking or not (0.1.9 is followed by 0.1.10); its notes carry the breaks.
// Empty history starts at 0.1.0. Commit the generated
// bump on its own before landing more changes; it is the next range boundary.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, posix } from "node:path";

const ROOT = join(import.meta.dir, "..");

function read(p: string): string {
  return readFileSync(join(ROOT, p), "utf8");
}

function current(): string {
  return (JSON.parse(read("packages/engine/package.json")) as { version: string }).version;
}

/** Every file under `dir` (relative to ROOT) whose name passes `keep`, skipping build output. */
function walk(dir: string, keep: (name: string) => boolean, out: string[] = []): string[] {
  const full = join(ROOT, dir);
  if (!existsSync(full)) return out;
  for (const name of readdirSync(full).sort()) {
    if (["node_modules", "target", "dist", "cooked", "og-out", ".og", "references", "pkg", "scaffold"].includes(name)) continue;
    const p = posix.join(dir, name); // as git ls-files names it, on Windows too
    if (statSync(join(ROOT, p)).isDirectory()) walk(p, keep, out);
    else if (keep(name)) out.push(p);
  }
  return out;
}

interface Site {
  readonly path: string;
  /** Finds the version(s) in the text; replaces them. */
  readonly re: RegExp;
}

function sites(): Site[] {
  const s: Site[] = [];
  for (const p of ["packages/engine/package.json", "packages/create/package.json", "packages/knowledge/package.json"]) {
    s.push({ path: p, re: /("version":\s*")([^"]+)(")/g });
  }
  s.push({ path: "packages/engine/package.json", re: /("@origingame\/engine-(?:darwin-arm64|linux-x64|win32-x64)":\s*")([^"]+)(")/g });
  s.push({ path: "packages/engine/package.json", re: /("@origingame\/create-game":\s*")([^"]+)(")/g });
  s.push({ path: "packages/knowledge/scaffold/origin-engine.json", re: /("version":\s*")([^"]+)(")/g });
  // Projects: the authoritative JSON pin and package.json's dependency.
  const projectDirs = ["packages/create/template", "packages/engine/sheets", "templates", "tests/fixtures", "tests/acceptance", "crates/og-tests/reference-scene", "crates/og-api/examples", "packages/engine/tests/fixtures", "showcase", "scripts"];
  for (const d of projectDirs) {
    for (const p of walk(d, (n) => n === "og-project.json")) s.push({ path: p, re: /("engine":\s*")([^"]+)(")/g });
    for (const p of walk(d, (n) => n === "package.json")) {
      if (read(p).includes('"@origingame/engine"')) s.push({ path: p, re: /("@origingame\/engine":\s*")([^"]+)(")/g });
    }
  }
  // The workspace crates.
  for (const p of walk("crates", (n) => n === "Cargo.toml")) {
    if (/^version = "/m.test(read(p))) s.push({ path: p, re: /(^version = ")([^"]+)(")/m });
  }
  return s;
}

import { type Changelog, type Entry as ChangeEntry, CHANGELOG, collect, readLog, writeLog } from "./changelog.ts";

const tracked = (...globs: string[]): string[] =>
  execFileSync("git", ["ls-files", "-z", "--", ...globs], { cwd: ROOT, encoding: "utf8" }).split("\0").filter(Boolean);
const semver = (v: string) => v.split(".").map(Number) as [number, number, number];
const above = (v: string, version: string) => {
  const [a, b] = [semver(v), semver(version)];
  return a[0] !== b[0] ? a[0] > b[0] : a[1] !== b[1] ? a[1] > b[1] : a[2] > b[2];
};

/**
 * What would refuse or misdescribe `version` once released: a tracked
 * og-project.json that is no version site above (its pin would go stale),
 * and a minimum engine above it: an extension's `minEngine` (`og apply` refuses
 * the version), a vfx pack's assets.json `engine.version` (written from the
 * same spec field by scripts/vfx-pack.ts) and a script's literal `minEngine`
 * or `engine` pin (the next pack or scratch project it writes).
 */
function minimumProblems(version: string, siteFiles: ReadonlySet<string>): string[] {
  const out: string[] = [];
  for (const p of tracked("*og-project.json")) if (!siteFiles.has(p)) out.push(`${p}: an engine pin release-bump does not write (add its directory to sites())`);
  for (const p of tracked("*extension.json")) {
    const m = JSON.parse(read(p)) as { kind?: string; minEngine?: string };
    if (m.minEngine !== undefined && (!/^\d+\.\d+\.\d+$/.test(m.minEngine) || above(m.minEngine, version))) out.push(`${p}: minEngine ${m.minEngine}`);
    const assets = join(p, "..", "assets.json");
    if (m.kind === "vfx" && existsSync(join(ROOT, assets))) {
      const v = (JSON.parse(read(assets)) as { engine?: { version?: string } }).engine?.version;
      if (v !== undefined && above(v, version)) out.push(`${assets}: engine.version ${v}`);
    }
  }
  for (const p of tracked("scripts/*.ts", "scripts/*.sh", ":!*.test.ts")) {
    for (const m of read(p).matchAll(/"?(minEngine|engine)"?:\s*"(\d+\.\d+\.\d+)"/g)) if (above(m[2]!, version)) out.push(`${p}: ${m[1]} "${m[2]}"`);
  }
  return out;
}

function nextVersion(log: Changelog): string {
  const previous = log.versions[0]?.version;
  if (!previous) return "0.1.0";
  const [major, minor, patch] = previous.split(".").map(Number) as [number, number, number];
  return `${major}.${minor}.${patch + 1}`;
}

/** The current version has a release entry once the first release is made. */
function changelogProblems(log: Changelog, version: string): string[] {
  const out: string[] = [];
  if (log.versions.length && !log.versions.some((e) => e.version === version)) out.push(`${CHANGELOG}: no entry for ${version}`);
  return out;
}

/** Moves the unreleased entry into versions as `target`. */
function releaseChangelog(log: Changelog, target: string): void {
  const kind = log.versions.length ? "patch" : "minor";
  const entry: ChangeEntry = { version: target, date: new Date().toISOString().slice(0, 10), kind, ...log.unreleased };
  log.versions.unshift(entry);
  log.unreleased = { simulation: "unchanged", breaking: [], added: [], fixed: [] };
  writeLog(log);
}

function main(args: string[]): number {
  const check = args.includes("--check");
  if (args.length > 1 || args.some((a) => !["--check", "--print", "--next"].includes(a))) {
    process.stderr.write("usage: bun scripts/release-bump.ts [--next | --check | --print]\n");
    return 2;
  }
  const now = current();
  if (args.includes("--print")) {
    process.stdout.write(`${now}\n`);
    return 0;
  }
  const log = readLog();
  if (!check) log.unreleased = collect();
  const target = check ? now : nextVersion(log);
  if (args.includes("--next")) {
    process.stdout.write(`${target}\n`);
    return 0;
  }
  if (!check) releaseChangelog(log, target);
  const wrong: string[] = [];
  let changed = 0;
  for (const site of sites()) {
    const before = read(site.path);
    const want = target;
    let hit = 0;
    const after = before.replace(site.re, (_m, a: string, v: string, c: string) => {
      hit++;
      if (v !== want) wrong.push(`${site.path}: ${v}`);
      return `${a}${want}${c}`;
    });
    if (hit === 0) wrong.push(`${site.path}: no version found by ${site.re}`);
    if (!check && after !== before) {
      writeFileSync(join(ROOT, site.path), after);
      changed++;
    }
  }
  if (check) {
    wrong.push(...changelogProblems(readLog(), now));
    wrong.push(...minimumProblems(now, new Set(sites().map((s) => s.path))));
    if (wrong.length) {
      process.stderr.write(`release-bump --check: ${wrong.length} occurrence(s) differ from or exceed packages/engine's ${now}:\n${wrong.map((w) => `  ${w}`).join("\n")}\n`);
      return 1;
    }
    process.stdout.write(`release-bump --check: every occurrence is ${now}\n`);
    return 0;
  }
  process.stdout.write(`release-bump: ${now} -> ${target}, ${changed} file(s) written (${wrong.length} occurrence(s) moved); run \`cargo update --workspace --offline\` for Cargo.lock\n`);
  return 0;
}

if (import.meta.main) {
  try { process.exit(main(process.argv.slice(2))); }
  catch (error) { process.stderr.write(`release-bump: ${(error as Error).message}\n`); process.exit(1); }
}
