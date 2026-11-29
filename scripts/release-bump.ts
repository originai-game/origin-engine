// The one version of the five packages, written everywhere it occurs or
// checked equal everywhere (docs/release.md §3).
//
//   bun scripts/release-bump.ts --next      print the version selected from unreleased changes
//   bun scripts/release-bump.ts             fold changes and write that version everywhere
//   bun scripts/release-bump.ts --check     exit 1 naming every occurrence that differs from packages/engine's
//   bun scripts/release-bump.ts --print     print the current version
//
// What carries the version: the three package.json of packages/ (and
// @origingame/engine's optionalDependencies on its platform packages), the
// scaffold's origin-engine.json (engine.version and template.version), every
// project's og-project.json engine and `"@origingame/engine": "<v>"` dependency
// (templates/, the former test sample tests/fixtures/ and the benches),
// and the workspace
// crates' Cargo.toml (og --version prints og-cli's). Cargo.lock
// follows through `cargo update --workspace --offline`, run by release.sh.
//
// packages/engine/changelog.json (the one changelog, which the platform
// reads): a bump first folds changelog/unreleased/'s fragments into
// `unreleased` (scripts/changelog.ts), then moves `unreleased` into `versions` as
// the new version, dated today (UTC). Breaking changes bump minor; other
// changes bump patch. Empty history starts at 0.1.0.

import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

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
    const p = join(dir, name);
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
  for (const p of ["packages/engine/package.json", "packages/create/package.json", "packages/design/package.json", "packages/knowledge/package.json"]) {
    s.push({ path: p, re: /("version":\s*")([^"]+)(")/g });
  }
  s.push({ path: "packages/engine/package.json", re: /("@origingame\/engine-(?:darwin-arm64|linux-x64|win32-x64)":\s*")([^"]+)(")/g });
  s.push({ path: "packages/engine/package.json", re: /("@origingame\/create-game":\s*")([^"]+)(")/g });
  s.push({ path: "packages/knowledge/scaffold/origin-engine.json", re: /("version":\s*")([^"]+)(")/g });
  // Projects: the authoritative JSON pin and package.json's dependency.
  const projectDirs = ["packages/create/template", "packages/engine/sheets", "templates", "tests/fixtures", "crates/og-tests/reference-scene", "packages/engine/tests/fixtures", "showcase"];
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

import { type Changelog, type Entry as ChangeEntry, CHANGELOG, FRAGMENTS, check as checkFragments, fold, foldInto, fragmentNames, readLog, writeLog } from "./changelog.ts";

function nextVersion(log: Changelog): string {
  const previous = log.versions[0]?.version;
  if (!previous) return "0.1.0";
  const [major, minor, patch] = previous.split(".").map(Number) as [number, number, number];
  return log.unreleased.breaking.length ? `${major}.${minor + 1}.0` : `${major}.${minor}.${patch + 1}`;
}

/** Problems with the changelog for `version` (an entry, well formed, its fragments too); empty when fine. */
function changelogProblems(log: Changelog, version: string): string[] {
  const out: string[] = [];
  if (log.versions.length && !log.versions.some((e) => e.version === version)) out.push(`${CHANGELOG}: no entry for ${version}`);
  out.push(...checkFragments());
  return out;
}

/** Moves the unreleased entry into versions as `target`. */
function releaseChangelog(target: string): string | null {
  const problems = checkFragments();
  if (problems.length) return `the changelog fragments do not fold:\n${problems.map((p) => `  ${p}`).join("\n")}`;
  if (readLog().versions.some((e) => e.version === target)) return null;
  fold();
  const log = readLog();
  const kind = !log.versions.length || log.unreleased.breaking.length ? "minor" : "patch";
  const entry: ChangeEntry = { version: target, date: new Date().toISOString().slice(0, 10), kind, ...log.unreleased };
  log.versions.unshift(entry);
  log.unreleased = { simulation: "unchanged", breaking: [], added: [], fixed: [] };
  writeLog(log);
  return null;
}

function main(args: string[]): number {
  const check = args.includes("--check");
  const now = current();
  if (args.includes("--print")) {
    process.stdout.write(`${now}\n`);
    return 0;
  }
  if (args.length > 1 || args.some((a) => !["--check", "--print", "--next"].includes(a))) {
    process.stderr.write("usage: bun scripts/release-bump.ts [--next | --check | --print]\n");
    return 2;
  }
  const problems = checkFragments();
  if (problems.length) {
    process.stderr.write(`${problems.join("\n")}\n`);
    return 1;
  }
  const log = readLog();
  log.unreleased = foldInto(log.unreleased, fragmentNames().map((n) => JSON.parse(read(`${FRAGMENTS}/${n}`))));
  const target = check ? now : nextVersion(log);
  if (args.includes("--next")) {
    process.stdout.write(`${target}\n`);
    return 0;
  }
  if (!check) {
    const refused = releaseChangelog(target);
    if (refused) {
      process.stderr.write(`release-bump: ${refused}\n`);
      return 1;
    }
  }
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
    if (wrong.length) {
      process.stderr.write(`release-bump --check: ${wrong.length} occurrence(s) differ from packages/engine's ${now}:\n${wrong.map((w) => `  ${w}`).join("\n")}\n`);
      return 1;
    }
    process.stdout.write(`release-bump --check: every occurrence is ${now}\n`);
    return 0;
  }
  process.stdout.write(`release-bump: ${now} -> ${target}, ${changed} file(s) written (${wrong.length} occurrence(s) moved); run \`cargo update --workspace --offline\` for Cargo.lock\n`);
  return 0;
}

if (import.meta.main) process.exit(main(process.argv.slice(2)));
