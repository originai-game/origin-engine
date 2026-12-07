// Uploads one version's download-channel files to the platform
// (docs/release.md §3; the owner, 2026-11-05: no GitHub release, no npm),
// which serves them at https://origingame.ai/downloads/engine/<version>/.
// scripts/release.sh publish runs it after its own checks.
//
//   bun scripts/release-publish.ts <dir> --version <v> [--dry-run] [--frames <evidence-url>]
//
// The platform's contract, with B the version's URL
// (OG_ENGINE_UPLOAD_URL/<v>, default https://origingame.ai/downloads/engine/<v>)
// and every request carrying `Authorization: Bearer
// $OG_PLATFORM_ENGINE_UPLOAD_TOKEN` (a project secret):
//
//   1. PUT B/SHA256SUMS            the signed list (the archives, manifest.json, and the version's
//                                  install.sh and install.ps1); re-uploading it voids an earlier signature
//   2. PUT B/SHA256SUMS.minisig    verified at once against the engine's key (422 signature_invalid)
//   3. PUT B/<file>                each file the list names (422 sha256_mismatch, not_signed)
//   4. POST B/publish              everything verified again, the manifest checked against the path and
//                                  the list (409 incomplete); answers {version, verified:false, latest:false, ...}
//   5. POST B/verify               records evidence; answers {version, verified:true, latest, verification}
//
// A published version is never overwritten (409 version_exists): a rerun on
// one whose SHA256SUMS on the site is this one reports it published and
// stops; any other bytes are refused. Publication never moves latest.
// --frames records full verification with POST B/verify after checking local
// host/container receipts, previews and the supplied GPU frame review evidence.

import { readFileSync, statSync } from "node:fs";
import { createHash } from "node:crypto";
import { join, resolve } from "node:path";
import { VERSION_RE } from "../packages/launcher/og.ts";

const argv = process.argv.slice(2);
const opt = (n: string) => {
  const i = argv.indexOf(n);
  return i >= 0 ? argv[i + 1] : undefined;
};
const dir = resolve(argv.find((a, i) => !a.startsWith("--") && !["--version", "--frames"].includes(argv[i - 1] ?? "")) ?? ".");
const version = opt("--version");
const dry = argv.includes("--dry-run");
const frames = opt("--frames");

function die(why: string): never {
  process.stderr.write(`release-publish: ${why}\n`);
  process.exit(1);
}
const say = (s: string) => process.stdout.write(`release-publish: ${s}\n`);
if (argv.includes("--frames") && !frames) die("--frames needs an evidence URL");
if (!version || !VERSION_RE.test(version)) die("usage: bun scripts/release-publish.ts <dir> --version <x.y.z> [--dry-run] [--frames <evidence-url>]");
const rawBase = (process.env.OG_ENGINE_UPLOAD_URL ?? "https://origingame.ai/downloads/engine").replace(/\/+$/, "");
if (!/^https:\/\//.test(rawBase) && !/^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?(\/|$)/.test(rawBase)) {
  die(`OG_ENGINE_UPLOAD_URL must use https:// (got '${rawBase}')`);
}
const base = `${rawBase}/${version}`;
const token = process.env.OG_PLATFORM_ENGINE_UPLOAD_TOKEN;
if (!dry && !token) die("no OG_PLATFORM_ENGINE_UPLOAD_TOKEN (the project secret of origingame/origin-engine)");

const sums = readFileSync(join(dir, "SHA256SUMS"));
const listed = sums.toString("utf8").split("\n").filter(Boolean).map((l) => l.split(/\s+/)[1]!);
if (!listed.includes("manifest.json")) die("SHA256SUMS names no manifest.json: run scripts/release.sh sign (or archive) again");

async function call(method: "PUT" | "POST", path: string, body?: Uint8Array, type = "application/octet-stream"): Promise<{ status: number; text: string }> {
  if (dry) {
    say(`+ ${method} ${base}/${path}${body ? `  ${body.length} bytes` : ""} (dry run)`);
    return { status: 200, text: "" };
  }
  const r = await fetch(`${base}/${path}`, {
    method,
    headers: { authorization: `Bearer ${token}`, ...(body ? { "content-type": type } : {}) },
    body,
    redirect: "error",
    signal: AbortSignal.timeout(120_000),
  });
  return { status: r.status, text: (await r.text()).trim() };
}

const expect = (r: { status: number; text: string }, what: string) => {
  if (r.status >= 200 && r.status < 300) return;
  die(`${what} answered ${r.status}: ${r.text.slice(0, 500)}`);
};

// A review is a coordinator attestation, not a claim made by a GPU-less test.
if (frames !== undefined) {
  if (!/^https:\/\//.test(frames)) die("--frames requires an HTTPS evidence URL for reviewed native Vulkan and WebGPU frames");
  const record = JSON.parse(readFileSync(join(dir, "release.json"), "utf8"));
  const previews = JSON.parse(readFileSync(join(dir, "looks-render.json"), "utf8"));
  if (record.version !== version || record.dirty || !record.verified?.host || !record.verified?.container || !record.looks) die("promotion requires a clean version with host/container install receipts and previews");
  if (previews.engine !== version || previews.revision !== record.revision || previews.dirty) die("preview identity differs from the release");
  const body = new TextEncoder().encode(JSON.stringify({
    checksums: createHash("sha256").update(sums).digest("hex"),
    host: record.verified.host,
    container: record.verified.container,
    previews,
    frames: { at: new Date().toISOString(), evidence: frames },
  }));
  const result = await call("POST", "verify", body, "application/json");
  expect(result, "POST verify");
  say(dry ? "dry run; verification not recorded" : `verified ${version}: ${result.text}`);
  process.exit(0);
}

// Published already? The site's SHA256SUMS is public: the same bytes are this version, published.
if (!dry) {
  const live = await fetch(`${base}/SHA256SUMS`, {
    redirect: "error",
    signal: AbortSignal.timeout(30_000),
  });
  if (live.ok) {
    const there = new Uint8Array(await live.arrayBuffer());
    if (Buffer.from(there).equals(sums)) {
      say(`${version} is already published with these files: ${base}/`);
      process.exit(0);
    }
    die(`${version} is already published with another SHA256SUMS; a published version never changes`);
  }
}

expect(await call("PUT", "SHA256SUMS", sums), "PUT SHA256SUMS");
expect(await call("PUT", "SHA256SUMS.minisig", readFileSync(join(dir, "SHA256SUMS.minisig"))), "PUT SHA256SUMS.minisig");
for (const f of listed) {
  const bytes = readFileSync(join(dir, f));
  expect(await call("PUT", f, bytes), `PUT ${f}`);
  if (!dry) say(`${f} uploaded (${statSync(join(dir, f)).size} bytes)`);
}
const done = await call("POST", "publish");
expect(done, "POST publish");
say(dry ? "dry run; nothing uploaded" : `published ${version}: ${done.text}`);
