// Release notes come from commits after the last first-parent commit touching
// packages/engine/changelog.json. Only the release bump (and the one-time
// fragment preservation migration) writes that generated file. Commit a bump
// on its own, before landing more changes. No tags or dates define the range.
// A complete Git history is required; missing history/boundaries fail closed.
//
// Commit syntax (case-sensitive, each footer occupies exactly one line):
//   feat(og.member): added summary       -> added { member, summary }
//   fix: repaired summary               -> fixed string (scope is optional)
//   refactor(og.old)!: removed old input -> breaking { member, change, fix }
//
//   BREAKING CHANGE: Write og.new instead of og.old.
//   Simulation: changed
//   Engine-Find: ["og.old"]
//   Engine-Codemod: {"kind":"..."}
//
// `!` works with any conventional commit type; it requires a member scope
// and exactly one nonempty BREAKING CHANGE fix footer. A breaking feat/fix
// appears only in breaking. Engine-Find (string[]) and Engine-Codemod (object)
// are optional breaking metadata, carried verbatim to the existing contract.
// Simulation is optional (default unchanged), accepts changed or unchanged,
// and works even on a commit without a release note. Other subjects are ignored.
// Malformed reserved footers/breaking subjects refuse release, not silently drop
// a migration. Ordinary body prose is not a note. Commits are oldest-first,
// including side-branch commits newly reachable since the boundary. Merge
// subjects are usually ignored; an explicit conventional note is included.
//
// A landed commit whose notes are malformed is corrected, never rewritten:
// scripts/changelog-amendments.json maps its full SHA to footer lines read
// as though they ended its message, replacing its own footers of the same name.
//
//   bun scripts/changelog.ts notes [<version>]
// No version: preserved unreleased notes plus commits; named: published JSON.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export const ROOT = join(import.meta.dir, "..");
export const CHANGELOG = "packages/engine/changelog.json";
export const AMENDMENTS = "scripts/changelog-amendments.json";

export interface Breaking {
  member: string;
  change: string;
  fix: string;
  find?: string[];
  codemod?: Record<string, unknown>;
}
export type Note = { member: string; summary: string } | string;
export interface Entry {
  version?: string;
  date?: string;
  kind?: "patch" | "minor";
  simulation: "unchanged" | "changed";
  breaking: Breaking[];
  added: Note[];
  fixed: Note[];
}
export interface Changelog {
  about?: string;
  unreleased: Entry;
  versions: Entry[];
}

export function readLog(root = ROOT): Changelog {
  return JSON.parse(readFileSync(join(root, CHANGELOG), "utf8")) as Changelog;
}

export function writeLog(log: Changelog, root = ROOT): void {
  writeFileSync(join(root, CHANGELOG), `${JSON.stringify(log, null, 2)}\n`);
}

function git(root: string, ...args: string[]): string {
  return execFileSync("git", args, { cwd: root, encoding: "utf8", maxBuffer: 32 * 1024 * 1024 }).trim();
}

/** The generated log is a checkpoint, never a manually edited notes source. */
export function collect(root = ROOT): Entry {
  if (git(root, "rev-parse", "--is-shallow-repository") !== "false") {
    throw new Error("release notes need complete Git history; fetch --unshallow first");
  }
  if (git(root, "status", "--porcelain", "--", CHANGELOG)) {
    throw new Error(`commit ${CHANGELOG} before collecting another release (commit a release bump on its own)`);
  }
  const boundary = git(root, "log", "-1", "--first-parent", "--format=%H", "HEAD", "--", CHANGELOG);
  if (!boundary) throw new Error(`no committed ${CHANGELOG} release boundary`);
  const preserved = readLog(root).unreleased;
  const entry: Entry = { ...preserved, breaking: [...preserved.breaking], added: [...preserved.added], fixed: [...preserved.fixed] };
  const amendments: Record<string, string[]> = existsSync(join(root, AMENDMENTS))
    ? JSON.parse(readFileSync(join(root, AMENDMENTS), "utf8"))
    : {};
  const commits = git(root, "log", "--reverse", "--topo-order", "--format=%H", `${boundary}..HEAD`);
  for (const sha of commits.split("\n").filter(Boolean)) {
    const footers = amendments[sha] ?? [];
    const replaced = new Set(footers.map(line => line.slice(0, line.indexOf(":") + 1)));
    const own = git(root, "show", "-s", "--format=%B", sha)
      .split("\n")
      .filter(line => ![...replaced].some(name => line.startsWith(name)))
      .join("\n");
    const message = footers.length ? `${own}\n\n${footers.join("\n")}` : own;
    try {
      appendCommit(entry, message);
    } catch (error) {
      throw new Error(`${sha}: ${(error as Error).message}`);
    }
  }
  return entry;
}

function appendCommit(entry: Entry, message: string): void {
  const [subject = "", ...body] = message.split("\n");
  const header = /^(\w+)(?:\(([^()\n]+)\))?(!)?: (\S.*)$/.exec(subject);
  const footer = (name: string): string | undefined => {
    const lines = body.filter(line => line.startsWith(`${name}:`));
    if (lines.length > 1) throw new Error(`use at most one ${name}: footer`);
    if (!lines.length) return undefined;
    const value = lines[0]!.slice(name.length + 1).trim();
    if (!value) throw new Error(`${name}: must not be empty`);
    return value;
  };
  const fix = footer("BREAKING CHANGE");
  const simulation = footer("Simulation");
  const find = footer("Engine-Find");
  const codemod = footer("Engine-Codemod");
  if (simulation !== undefined && simulation !== "changed" && simulation !== "unchanged") throw new Error("Simulation: must be changed or unchanged");
  if (simulation === "changed") entry.simulation = "changed";
  if (!header) {
    if (/^[^:\n]*!:/.test(subject) || fix || find || codemod) throw new Error("breaking notes require type(member)!: change and BREAKING CHANGE: write-this-instead text");
    return;
  }
  const [, type, member, breaking, summary] = header;
  if (breaking) {
    if (!member?.trim() || !fix) throw new Error("breaking notes require a member scope and BREAKING CHANGE: write-this-instead text");
    const note: Breaking = { member, change: summary!, fix };
    if (find !== undefined) {
      const value: unknown = JSON.parse(find);
      if (!Array.isArray(value) || !value.every(v => typeof v === "string" && v.trim())) throw new Error("Engine-Find: must be a JSON string array");
      note.find = value;
    }
    if (codemod !== undefined) {
      const value: unknown = JSON.parse(codemod);
      if (typeof value !== "object" || value === null || Array.isArray(value)) throw new Error("Engine-Codemod: must be a JSON object");
      note.codemod = value as Record<string, unknown>;
    }
    entry.breaking.push(note);
  } else {
    if (fix || find || codemod) throw new Error("breaking footers require ! in the subject");
    const note: Note = member ? { member, summary: summary! } : summary!;
    if (type === "feat") entry.added.push(note);
    if (type === "fix") entry.fixed.push(note);
  }
}

const line = (n: Note) => (typeof n === "string" ? `- ${n}` : `- **${n.member}.** ${n.summary}`);

/** One version's release notes in Markdown. */
export function notes(e: Entry, title: string): string {
  const out = [`## ${title}`, ""];
  const tick = e.simulation === "changed" ? "may step differently from the version before" : "steps as the version before";
  const what = e.breaking.length ? "Breaking: a game may need edits to upgrade (`og upgrade` applies the codemods and lists the rest)" : "Compatible: a game runs as written";
  out.push(`${e.version === undefined ? `Unreleased. ${what}` : what}; a game's simulation ${tick}.`, "");
  if (e.breaking.length) {
    out.push("### Breaking", "");
    for (const b of e.breaking) out.push(`- **${b.member}.** ${b.change} *Fix:* ${b.fix}`);
    out.push("");
  }
  if (e.added.length) out.push("### Added", "", ...e.added.map(line), "");
  if (e.fixed.length) out.push("### Fixed", "", ...e.fixed.map(line), "");
  return `${out.join("\n").trimEnd()}\n`;
}

function main(args: string[]): number {
  const [verb, arg] = args;
  if (verb !== "notes" || args.length > 2) {
    process.stderr.write("usage: bun scripts/changelog.ts notes [<version>]\n");
    return 2;
  }
  const entry = arg ? readLog().versions.find(v => v.version === arg) : collect();
  if (!entry) throw new Error(`${CHANGELOG} has no version ${arg}`);
  process.stdout.write(notes(entry, arg ? `${entry.version} — ${entry.date}` : "Unreleased"));
  return 0;
}

if (import.meta.main) {
  try { process.exit(main(process.argv.slice(2))); }
  catch (error) { process.stderr.write(`changelog: ${(error as Error).message}\n`); process.exit(1); }
}
