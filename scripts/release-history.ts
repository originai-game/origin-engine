#!/usr/bin/env bun
// What each build main moved to brought, newest first: main/releases.json,
// which origingame.ai lists beside the engine's documentation.
//
//   bun scripts/release-history.ts <sha> --out <file> [--from <releases.json>] [--base <url>]
//
// Adds <sha>, a published build, after the newest build <file> --from holds
// (without --from, after the build main/latest.json names, itself listed with
// nothing it brought: what came before it is not known). A build already
// there is left as it is. Per build: `features`, the subjects of its feat
// commits since the build before, and `added`, the public API entries that
// build's engine-docs-v1.json did not have. The last KEEP builds are kept.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

const BUILDS = "https://origin-engine-builds.s3.bhs.io.cloud.ovh.net";
const KEEP = 12;

interface Docs { url: string; sha256: string }
interface Entry { name: string; kind: string; module: string }
export interface Release {
  version: string;
  revision: string;
  builtAt: string;
  docs: Docs;
  /** `scope` is what the commit names in brackets, "" for none. */
  features: { scope: string; summary: string; breaking: boolean; revision: string }[];
  added: Entry[];
}

/** The feat commits among `git log --format=%H%x09%s` lines. */
export function features(log: string): Release["features"] {
  return log.split("\n").flatMap(line => {
    const m = /^([0-9a-f]{40})\tfeat(?:\(([^)]*)\))?(!?): (.+)$/.exec(line);
    return m ? [{ scope: m[2] ?? "", summary: m[4]!, breaking: m[3] === "!", revision: m[1]! }] : [];
  });
}

/** The entries of `next` whose name and kind `prev` has not. A record's fields and a class's members come with their owner. */
export function added(prev: readonly Entry[], next: readonly Entry[]): Entry[] {
  const key = (e: Entry) => `${e.kind}\t${e.name}`;
  const had = new Set(prev.map(key));
  const seen = new Set<string>();
  return next.flatMap(e => {
    if (e.kind === "column" || e.kind === "member" || had.has(key(e)) || seen.has(key(e))) return [];
    seen.add(key(e));
    return [{ name: e.name, kind: e.kind, module: e.module }];
  });
}

async function main() {
  const args = process.argv.slice(2);
  const opt = (name: string) => { const i = args.indexOf(name); return i < 0 ? undefined : args[i + 1]; };
  const sha = args[0], out = opt("--out"), from = opt("--from"), base = opt("--base") ?? BUILDS;
  if (!/^[0-9a-f]{40}$/.test(sha ?? "") || !out) throw new Error("usage: bun scripts/release-history.ts <sha> --out <file> [--from <releases.json>] [--base <url>]");
  const bytes = async (path: string) => {
    const r = await fetch(`${base}/${path}`, { headers: { "Cache-Control": "no-cache" }, signal: AbortSignal.timeout(60_000) });
    if (!r.ok) throw new Error(`release-history: ${base}/${path}: ${r.status}`);
    return Buffer.from(await r.arrayBuffer());
  };
  const build = async (path: string) => {
    const { version, revision, builtAt, docs } = JSON.parse((await bytes(path)).toString("utf8"));
    return { version, revision, builtAt, docs } as Pick<Release, "version" | "revision" | "builtAt" | "docs">;
  };
  const entries = async ({ revision, docs }: { revision: string; docs: Docs }) => {
    const doc = await bytes(`${revision}/engine-docs-v1.json`);
    if (createHash("sha256").update(doc).digest("hex") !== docs.sha256) throw new Error(`release-history: ${revision}: the documentation is not the one its build names`);
    return JSON.parse(doc.toString("utf8")).entries as Entry[];
  };

  const releases: Release[] = from
    ? JSON.parse(readFileSync(from, "utf8")).releases
    : [{ ...await build("main/latest.json"), features: [], added: [] }];
  if (!releases.some(r => r.revision === sha)) {
    const next = await build(`${sha}/build.json`), prev = releases[0]!;
    const log = execFileSync("git", ["log", "--format=%H%x09%s", `${prev.revision}..${sha}`], { encoding: "utf8", maxBuffer: 1 << 26 });
    releases.unshift({ ...next, features: features(log), added: added(await entries(prev), await entries(next)) });
  }
  writeFileSync(out, `${JSON.stringify({ releases: releases.slice(0, KEEP) })}\n`);
}

if (import.meta.main) await main();
