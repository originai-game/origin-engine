#!/usr/bin/env bun
/**
 * Prose references resolve. In the repository's guidance (AGENTS.md,
 * README.md, the project template's AGENTS.md): relative links and
 * their anchors, and backticked repository paths (a gitignored, generated path
 * counts). In every tracked text file: a `docs/<f>.md §<n or title>` or
 * `AGENTS.md §<title>` citation names a heading of that file, by number or by
 * the start of its title.
 */
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, normalize } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";

const git = (...args: string[]) => execFileSync("git", args, { encoding: "utf8", maxBuffer: 1 << 28 });
const tracked = git("ls-files", "-z").split("\0").filter(p => Boolean(p) && existsSync(p));
const trackedSet = new Set(tracked);
const topDirs = new Set(tracked.filter(p => p.includes("/")).map(p => p.split("/")[0]));
const docs = tracked.filter(p => p === "packages/create/template/AGENTS.md" || /^docs\/[^/]+\.md$/.test(p) ||
  (/(^|\/)(AGENTS|README)\.md$/.test(p) && !p.startsWith("third_party/")));

interface Heading { number?: string; title: string; slug: string }
const headingCache = new Map<string, Heading[]>();
function headings(file: string): Heading[] {
  let hs = headingCache.get(file);
  if (hs) return hs;
  hs = [];
  for (const line of stripFences(readFileSync(file, "utf8")).split("\n")) {
    const m = /^#{1,6}\s+(.*?)\s*#*\s*$/.exec(line);
    if (!m) continue;
    const text = m[1];
    const n = /^(\d+(?:\.\d+)*)\.?\s+(.*)$/.exec(text);
    const slug = text.toLowerCase().replace(/[^\p{L}\p{N} _-]/gu, "").replace(/ /g, "-");
    hs.push({ number: n?.[1], title: (n ? n[2] : text).replace(/`/g, ""), slug });
  }
  headingCache.set(file, hs);
  return hs;
}
function stripFences(text: string): string {
  let fenced = false;
  return text.split("\n").map(line => {
    if (/^\s*```/.test(line)) { fenced = !fenced; return ""; }
    return fenced ? "" : line;
  }).join("\n");
}
const ignored = (path: string) => spawnSync("git", ["check-ignore", "-q", "--no-index", path]).status === 0;
function pathExists(path: string): boolean {
  if (/[*?]/.test(path)) return [...new Bun.Glob(path).scanSync({ dot: true, onlyFiles: false })].length > 0;
  const p = normalize(path).replace(/\/$/, "");
  return trackedSet.has(p) || tracked.some(t => t.startsWith(p + "/")) || existsSync(p);
}

const failures: string[] = [];
const fail = (where: string, what: string) => failures.push(`${where}: ${what}`);

for (const doc of docs) {
  const lines = stripFences(readFileSync(doc, "utf8")).split("\n");
  lines.forEach((line, i) => {
    const where = `${doc}:${i + 1}`;
    for (const [, target] of line.matchAll(/\]\(([^)\s]+)\)/g)) {
      if (/^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith("/")) continue;
      const [path, anchor] = target.split("#", 2);
      const file = path ? normalize(join(dirname(doc), decodeURIComponent(path))) : doc;
      if (path && !pathExists(file) && !ignored(file)) { fail(where, `link ${target}: ${file} does not exist`); continue; }
      if (anchor !== undefined && file.endsWith(".md") && !headings(file).some(h => h.slug === anchor))
        fail(where, `link ${target}: no heading #${anchor} in ${file}`);
    }
    for (const [, span] of line.matchAll(/`([^`]+)`/g)) {
      for (let token of span.split(/\s+/)) {
        token = token.replace(/[),.;:]+$/, "").replace(/:\d+(-\d+)?$/, "").replace(/#.*$/, "");
        if (!/^[\w.@-]+(\/[\w.@*?-]+)+\/?$/.test(token) || !topDirs.has(token.split("/")[0])) continue;
        if (pathExists(token) || pathExists(join(dirname(doc), token)) || ignored(token)) continue;
        fail(where, `path \`${token}\` does not exist`);
      }
    }
  });
}

// Citations (`docs/<doc>.md §Section`, `<doc> §2.4`, `AGENTS.md §Ownership`),
// also split across comment lines: a doc that does not exist fails, including
// bare parenthetical citations to retired manuals removed from `docs/`.
const RETIRED_DOCS = ["design", "ui", "art", "ci", "release", "web-export"];
const DOCS = new Set([
  ...RETIRED_DOCS,
  ...tracked.filter(p => /^docs\/[^/]+\.md$/.test(p)).map(p => p.slice(5, -3)),
]);
const cite = /(?<![\w/.-])((?:\.\.\/)*(?:docs\/)?[\w-]+)(\.md)?`?\)? ?§ ?(?=([^§]{0,120}))/g;
const citing = git("grep", "-lI", "§", "--", ".", ":!third_party", ":!packages/engine/changelog.json").split("\n").filter(Boolean);
for (const file of citing) {
  // Join comment continuation lines; lineAt maps an offset back to its line.
  const raw = readFileSync(file, "utf8");
  let text = "";
  const lineAt: number[] = [];
  raw.split("\n").forEach((l, i) => {
    const body = i === 0 ? l : " " + l.replace(/^\s*(\/\/[!/]?|#|\*|--|<!--)?\s*/, "");
    text += body;
    for (let k = 0; k < body.length; k++) lineAt.push(i + 1);
  });
  for (const m of text.matchAll(cite)) {
    const name = m[1].replace(/^(\.\.\/)+/, ""), md = Boolean(m[2]);
    let target: string;
    if (name === "AGENTS" && md) target = "AGENTS.md";
    else if (name.startsWith("docs/")) target = name + ".md";
    else if (md && dirname(file) !== "." && existsSync(join(dirname(file), name + ".md")))
      target = normalize(join(dirname(file), name + ".md"));
    // A bare name cites only in parentheses: "", not "combat HUD design §4.1".
    else if (DOCS.has(name) && (md || text[m.index! - 1] === "(")) target = `docs/${name}.md`;
    else continue;
    if (!/^(docs\/[\w-]+\.md|AGENTS\.md)$/.test(target)) continue;
    const tail = m[3].slice(0, 120);
    const where = `${file}:${lineAt[m.index!]}`;
    if (tail.startsWith("<")) continue; // `§<section>`, a placeholder
    if (!existsSync(target)) { fail(where, `cites ${target}, which does not exist`); continue; }
    const hs = headings(target);
    const num = /^(\d+(?:\.\d+)*)/.exec(tail);
    if (num) {
      if (!hs.some(h => h.number === num[1])) fail(where, `cites ${target} §${num[1]}: no such section`);
      continue;
    }
    const words = tail.split(/[^\w' -]/)[0].trim().split(/\s+/).filter(Boolean).slice(0, 8).map(w => w.toLowerCase());
    if (!words.length) { fail(where, `cites ${target} § with no section`); continue; }
    const ok = hs.some(h => {
      const t = h.title.toLowerCase().split(/\s+/);
      const n = Math.min(t.length, words.length);
      return t.slice(0, n).every((w, k) => w === words[k] || (k === n - 1 && words[k].startsWith(w)));
    });
    if (!ok) fail(where, `cites ${target} §${words.join(" ")}: no such section`);
  }
}

if (failures.length) {
  console.error(failures.join("\n"));
  console.error(`docrefs: ${failures.length} reference(s) do not resolve`);
  process.exit(1);
}
console.log(`docrefs: ${docs.length} documents, every link, path and § citation resolves`);
