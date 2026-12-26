// The repository's binary assets live outside Git, in the platform's engine
// asset store, addressed by their SHA-256. A
// directory that owns pinned files keeps an `og-assets.json` beside them:
//
//   { "files": [{ "path", "sha256", "size", "visibility": "public"|"private", "delivery"?: "on-demand", "source"?, "licence"? }] }
//
// `path` is relative to the manifest's directory and stays inside it. The
// manifest names no location: every pin is read from
// <OG_ASSETS_URL>/api/engine-assets/sha256/<sha256>. The tool keeps a marked
// block in the same directory's .gitignore listing the pinned paths.
//
//   bun scripts/assets.ts ensure [--force] [dir...]          install every pin under dir (default: the repository), from the cache, the mirror, then the store;
//                                                            a file that is neither its pin nor a version this machine pinned or installed before is a
//                                                            local change: it is kept and reported, and replaced only with --force
//   bun scripts/assets.ts verify [dir...]                    ask the store that every pin is present at its size and as private as it says (no download)
//   bun scripts/assets.ts pin <dir> [--public|--private] <path...>
//                                                            pin files of dir as they are now, in dir/og-assets.json (created if missing). A new
//                                                            file says which; one pinned again stays what it was. Once pushed, a public file is
//                                                            open to everyone for good: the store takes nothing back
//   bun scripts/assets.ts unpin <dir> <path...>              drop pins of dir and delete each file that is still its pin (the cache keeps its bytes);
//                                                            a file changed since its pin is kept and reported
//   bun scripts/assets.ts push [dir...]                      upload every pinned file the store lacks; refuses a file that is not its pin
//   bun scripts/assets.ts status [dir...]                    list pinned files that are missing or modified
//   bun scripts/assets.ts on-demand <dir> <subdir> <copy>    for a packed copy of dir/subdir: remove the pins marked `"delivery": "on-demand"`
//                                                            and list them in copy/on-demand.json ({ files: [{ path, bytes, sha256, url }] }),
//                                                            from which og's cook installs one in the shared cache when a game first uses it
//
// Every machine shares one cache, $ORIGIN_ENGINE_CACHE/blobs/sha256/<ab>/<hex>
// (default ~/.cache/origin-engine), so a verified cache works offline.
// OG_ASSETS_MIRROR (a directory or URL laid out as sha256/<ab>/<hex>) is read
// before the store. Reading public objects needs no credentials; push and
// private objects use OG_ASSETS_KEY, else OG_PLATFORM_DEVELOPMENT_KEY.
// OG_ASSETS_MODE=offline allows only cache and directory mirrors; mirror
// also allows an explicit HTTP(S) mirror without redirects. Both disable
// store access (including verify and push). Unset for normal store access.
import { createHash, randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { isAbsolute, join, normalize, relative, resolve } from "node:path";

type Visibility = "public" | "private";
interface Pin { path: string; sha256: string; size: number; visibility: Visibility; delivery?: "on-demand"; source?: string; licence?: string }

const MANIFEST = "og-assets.json";
const STORE = (process.env.OG_ASSETS_URL ?? "https://origingame.ai").replace(/\/+$/, "");
const KEY = process.env.OG_ASSETS_KEY || process.env.OG_PLATFORM_DEVELOPMENT_KEY || undefined;
const CACHE = join(process.env.ORIGIN_ENGINE_CACHE || join(homedir(), ".cache", "origin-engine"), "blobs");
const MIRROR = process.env.OG_ASSETS_MIRROR?.replace(/\/+$/, "");
const MODE = process.env.OG_ASSETS_MODE;
const HTTP_MIRROR = /^https?:\/\//i.test(MIRROR ?? "");
if (MODE !== undefined && MODE !== "offline" && MODE !== "mirror") {
  fail(`invalid OG_ASSETS_MODE=${MODE}; use offline, mirror or leave it unset`);
}
if (MODE === "offline" && MIRROR && /^\w[\w+.-]*:\/\//i.test(MIRROR)) {
  fail("OG_ASSETS_MODE=offline requires a local directory for OG_ASSETS_MIRROR, not a URL");
}
const REPO = resolve(import.meta.dir, "..");
/** Directories a walk never enters (build output, installs, Git). */
const SKIP = new Set([".git", "node_modules", "target", ".og", "cooked", "og-out", "dist"]);
const PARALLEL = 6;
const VERIFY_BATCH = 1000;
const BEGIN = "# og-assets: the files og-assets.json pins, installed by `bun scripts/assets.ts ensure` (written by the tool)";
const END = "# og-assets end";

function fail(message: string): never {
  console.error(`assets: ${message}`);
  process.exit(1);
}
const sha256 = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");
const address = (sha: string) => `sha256/${sha.slice(0, 2)}/${sha}`;
const storeUrl = (sha: string) => `${STORE}/api/engine-assets/sha256/${sha}`;
const shown = (path: string) => relative(process.cwd(), path) || ".";

class Manifest {
  readonly dir: string;
  readonly file: string;
  pins: Pin[] = [];

  constructor(dir: string, create = false) {
    this.dir = resolve(dir);
    this.file = join(this.dir, MANIFEST);
    if (!existsSync(this.file)) {
      if (!create) fail(`${shown(this.file)} does not exist`);
      return;
    }
    const read = JSON.parse(readFileSync(this.file, "utf8")) as { files?: unknown };
    if (!read || Object.keys(read).some(key => key !== "files") || !Array.isArray(read.files)) fail(`${shown(this.file)}: expected { "files": [...] }`);
    for (const pin of read.files as Pin[]) {
      if (typeof pin.path !== "string" || !/^[a-f0-9]{64}$/.test(pin.sha256) || !Number.isSafeInteger(pin.size) || pin.size < 0
        || (pin.visibility !== "public" && pin.visibility !== "private")) {
        fail(`${shown(this.file)}: a pin needs path, sha256, size and visibility: ${JSON.stringify(pin)}`);
      }
      // An installed engine reads it from the store without credentials.
      if (pin.delivery !== undefined && (pin.delivery !== "on-demand" || pin.visibility !== "public")) fail(`${shown(this.file)}: delivery is "on-demand" on a public pin: ${JSON.stringify(pin)}`);
      this.at(pin.path);
    }
    this.pins = read.files as Pin[];
  }

  /** A pinned path on disk, refused when it leaves the manifest's directory. */
  at(path: string): string {
    const clean = normalize(path);
    if (isAbsolute(clean) || clean.startsWith("..") || path.includes("\\") || clean === ".") fail(`${shown(this.file)}: ${path} is not a path within ${shown(this.dir)}`);
    return join(this.dir, clean);
  }

  write(): void {
    this.pins.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
    writeFileSync(this.file, `${JSON.stringify({ files: this.pins }, null, 2)}\n`);
    ignore(this.dir, this.pins.map((p) => p.path));
  }
}

/** Rewrites the tool's block in dir/.gitignore to list `paths`, keeping every other line. */
function ignore(dir: string, paths: string[]): void {
  const file = join(dir, ".gitignore");
  const lines = existsSync(file) ? readFileSync(file, "utf8").split("\n") : [];
  const begin = lines.indexOf(BEGIN), end = lines.indexOf(END);
  const kept = begin >= 0 && end > begin ? [...lines.slice(0, begin), ...lines.slice(end + 1)] : lines;
  while (kept.length && kept[kept.length - 1] === "") kept.pop();
  const block = paths.length ? [BEGIN, ...paths.map((p) => `/${p.replace(/[*?[\\]/g, "\\$&")}`), END] : [];
  const out = [...kept, ...(kept.length && block.length ? [""] : []), ...block];
  writeFileSync(file, out.length ? `${out.join("\n")}\n` : "");
}

/** Every manifest at or under `dirs`, never following a directory symlink. */
function manifests(dirs: string[]): Manifest[] {
  const found: Manifest[] = [];
  const walk = (dir: string) => {
    if (existsSync(join(dir, MANIFEST))) found.push(new Manifest(dir));
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.isDirectory() && !SKIP.has(entry.name)) walk(join(dir, entry.name));
    }
  };
  for (const dir of dirs.length ? dirs : [REPO]) {
    if (!existsSync(dir) || !statSync(dir).isDirectory()) fail(`${dir} is not a directory`);
    walk(resolve(dir));
  }
  return found;
}

interface StatEntry { size: number; mtimeNs: string; ctimeNs: string; ino: string; sha256: string }
const STAT_CACHE = join(CACHE, "stat-cache.json");
const USE_STAT_CACHE = process.env.OG_ASSETS_NO_STAT_CACHE !== "1";
let statCache: Record<string, StatEntry> = {};
let statCacheDirty = false;
if (USE_STAT_CACHE) {
  try {
    const parsed = JSON.parse(readFileSync(STAT_CACHE, "utf8")) as unknown;
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) statCache = parsed as Record<string, StatEntry>;
  } catch { /* missing or unreadable cache falls back to hashing */ }
}

function saveStatCache(): void {
  if (!USE_STAT_CACHE || !statCacheDirty) return;
  try {
    mkdirSync(CACHE, { recursive: true });
    const part = `${STAT_CACHE}.${process.pid}.${randomBytes(4).toString("hex")}.part`;
    writeFileSync(part, JSON.stringify(statCache));
    renameSync(part, STAT_CACHE);
    statCacheDirty = false;
  } catch { /* an unwritable cache only costs the next hash */ }
}

function matches(path: string, pin: Pin, allowStatCache = true): boolean {
  let st: ReturnType<typeof statSync>;
  try { st = statSync(path, { bigint: true }); } catch { return false; }
  if (!st.isFile() || Number(st.size) !== pin.size) return false;
  const abs = resolve(path);
  const mtimeNs = String(st.mtimeNs), ctimeNs = String(st.ctimeNs), ino = String(st.ino);
  if (allowStatCache && USE_STAT_CACHE) {
    const entry = statCache[abs];
    if (entry && entry.size === pin.size && entry.mtimeNs === mtimeNs && entry.ctimeNs === ctimeNs && entry.ino === ino) {
      return entry.sha256 === pin.sha256;
    }
  }
  const actual = sha256(readFileSync(path));
  if (USE_STAT_CACHE) {
    statCache[abs] = { size: pin.size, mtimeNs, ctimeNs, ino, sha256: actual };
    statCacheDirty = true;
  }
  return actual === pin.sha256;
}

function install(path: string, bytes: Uint8Array, digest?: string): void {
  mkdirSync(join(path, ".."), { recursive: true });
  const part = `${path}.${randomBytes(6).toString("hex")}.part`;
  writeFileSync(part, bytes);
  renameSync(part, path);
  if (USE_STAT_CACHE && digest) {
    try {
      const st = statSync(path, { bigint: true });
      statCache[resolve(path)] = { size: bytes.length, mtimeNs: String(st.mtimeNs), ctimeNs: String(st.ctimeNs), ino: String(st.ino), sha256: digest };
      statCacheDirty = true;
    } catch { /* ignore */ }
  }
}

/** The bytes at `url`, `null` when it holds none. */
async function download(url: string, headers: Record<string, string> = {}): Promise<Uint8Array | null> {
  const response = await fetch(url, { headers, redirect: MODE === "mirror" ? "manual" : "follow" });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`answered ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

/** The pinned bytes from the cache, the mirror or the store, each checked; the cache keeps what was fetched. */
async function obtain(pin: Pin): Promise<Uint8Array> {
  const cached = join(CACHE, address(pin.sha256));
  if (matches(cached, pin)) return new Uint8Array(readFileSync(cached));
  const sources: [string, () => Promise<Uint8Array | null>][] = [];
  if (MIRROR) {
    const at = HTTP_MIRROR ? `${MIRROR}/${address(pin.sha256)}` : join(MIRROR, address(pin.sha256));
    sources.push([`the mirror ${MIRROR}`, async () => (HTTP_MIRROR ? download(at) : existsSync(at) ? new Uint8Array(readFileSync(at)) : null)]);
  }
  if (MODE === undefined) sources.push(pin.visibility === "private" && !KEY
    ? ["the store", async () => { throw new Error("a private object needs OG_ASSETS_KEY or OG_PLATFORM_DEVELOPMENT_KEY"); }]
    : ["the store", () => download(storeUrl(pin.sha256), pin.visibility === "private" ? { authorization: `Bearer ${KEY}` } : {})]);
  const tried: string[] = [existsSync(cached) ? "the cache holds other bytes" : "not in the cache"];
  for (const [where, read] of sources) {
    try {
      const bytes = await read();
      if (bytes && bytes.length === pin.size && sha256(bytes) === pin.sha256) {
        try { install(cached, bytes, pin.sha256); } catch { /* an unwritable cache only costs the next fetch */ }
        return bytes;
      }
      tried.push(bytes ? `${where} holds other bytes` : `${where} has none`);
    } catch (e) {
      tried.push(`${where}: ${(e as Error).message ?? e}`);
    }
  }
  if (MODE) tried.push(`store disabled by OG_ASSETS_MODE=${MODE}`);
  throw new Error(tried.join("; "));
}

/** Runs `job` over `items`, a few at once. */
async function each<T>(items: readonly T[], job: (item: T) => Promise<void>): Promise<void> {
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(PARALLEL, items.length) }, async () => {
    while (next < items.length) await job(items[next++]!);
  }));
}

type Located = { manifest: Manifest; pin: Pin; path: string };
const located = (list: Manifest[]): Located[] => list.flatMap((manifest) => manifest.pins.map((pin) => ({ manifest, pin, path: manifest.at(pin.path) })));

/** The store's answer for each address: its size and visibility, absent when it has none (or hides a private one). */
async function present(hashes: string[]): Promise<Map<string, { size: number; visibility: Visibility }>> {
  const found = new Map<string, { size: number; visibility: Visibility }>();
  const unique = [...new Set(hashes)];
  for (let i = 0; i < unique.length; i += VERIFY_BATCH) {
    const response = await fetch(`${STORE}/api/engine-assets/verify`, {
      method: "POST",
      headers: { "content-type": "application/json", ...(KEY ? { authorization: `Bearer ${KEY}` } : {}) },
      body: JSON.stringify({ objects: unique.slice(i, i + VERIFY_BATCH).map((sha) => ({ sha256: sha })) }),
    }).catch((e) => fail(`could not reach ${STORE}: ${e}`));
    if (!response.ok) fail(`${STORE}/api/engine-assets/verify answered ${response.status}: ${(await response.text()).slice(0, 300)}`);
    const { objects } = (await response.json()) as { objects: { sha256: string; present: boolean; size?: number; visibility?: Visibility }[] };
    for (const o of objects) if (o.present) found.set(o.sha256, { size: o.size!, visibility: o.visibility! });
  }
  return found;
}

/** The pins kept private whose bytes the store gives to everyone, unless another of `all` means them to be public. */
function exposed(all: Located[], stored: Map<string, { visibility: Visibility }>): string[] {
  const open = new Set(all.filter(({ pin }) => pin.visibility === "public").map(({ pin }) => pin.sha256));
  return all.filter(({ pin }) => pin.visibility === "private" && !open.has(pin.sha256) && stored.get(pin.sha256)?.visibility === "public")
    .map(({ pin, path }) => `${shown(path)}: pinned private, but the store holds ${pin.sha256} as public, open to everyone; only the platform's operators can delete it there`);
}

function finish(problems: string[], done: string): void {
  saveStatCache();
  if (problems.length) fail(`${problems.length} pinned file${problems.length === 1 ? "" : "s"}:\n  ${problems.sort().join("\n  ")}`);
  console.log(`assets: ${done}`);
}

const [command, ...rest] = process.argv.slice(2);
if (MODE && (command === "verify" || command === "push")) {
  fail(`${command} requires the store, disabled by OG_ASSETS_MODE=${MODE}`);
}
if (command === "ensure") {
  const force = rest.includes("--force");
  const all = located(manifests(rest.filter((a) => a !== "--force")));
  const problems: string[] = [];
  let fetched = 0;
  await each(all, async ({ pin, path }) => {
    if (matches(path, pin)) return;
    // A file left by an earlier pin is in the cache, which keeps every version pinned or
    // installed here; any other bytes are work nobody pinned, and replacing them loses it.
    if (!force && existsSync(path) && statSync(path).isFile() && !existsSync(join(CACHE, address(sha256(readFileSync(path)))))) {
      problems.push(`${shown(path)}: changed and not pinned; pin it (bun scripts/assets.ts pin <dir> <path>) or restore its pin (ensure --force)`);
      return;
    }
    try {
      install(path, await obtain(pin), pin.sha256);
      fetched++;
    } catch (e) {
      problems.push(`${shown(path)}: ${(e as Error).message}`);
    }
  });
  finish(problems, `${all.length} pinned files ready (${fetched} installed)`);
} else if (command === "verify") {
  const all = located(manifests(rest));
  const stored = await present(all.map((l) => l.pin.sha256));
  const problems = all.flatMap(({ pin, path }) => {
    const at = stored.get(pin.sha256);
    if (!at) return [`${shown(path)}: the store has no ${pin.sha256}${pin.visibility === "private" && !KEY ? " (or hides it: a private object needs a key)" : ""}`];
    return at.size === pin.size ? [] : [`${shown(path)}: the store holds ${at.size} bytes, the pin ${pin.size}`];
  });
  finish([...problems, ...exposed(all, stored)], `the store holds all ${all.length} pinned files`);
} else if (command === "pin" && rest.length >= 2) {
  const [dir, ...args] = rest;
  const [open, closed] = [args.includes("--public"), args.includes("--private")];
  if (open && closed) fail("a file is pinned --public or --private, not both");
  const paths = args.filter((a) => a !== "--public" && a !== "--private");
  if (!paths.length) fail("name the files to pin");
  const manifest = new Manifest(dir!, true);
  const pinned: Pin[] = [];
  for (const path of paths) {
    const file = manifest.at(path);
    if (!existsSync(file) || !statSync(file).isFile()) fail(`${shown(file)} is not a file`);
    const bytes = new Uint8Array(readFileSync(file));
    const digest = sha256(bytes);
    const name = normalize(path);
    const old = manifest.pins.find((p) => p.path === name);
    const visibility = open ? "public" : closed ? "private" : old?.visibility;
    if (!visibility) fail(`${shown(file)} is new: pin it --private, or --public to let everyone download it for good once it is pushed`);
    manifest.pins = manifest.pins.filter((p) => p.path !== name);
    // A file pinned again keeps its provenance.
    const pin: Pin = { ...old, path: name, sha256: digest, size: bytes.length, visibility };
    manifest.pins.push(pin);
    pinned.push(pin);
    install(join(CACHE, address(digest)), bytes, digest);
  }
  manifest.write();
  saveStatCache();
  for (const pin of pinned) console.log(`  ${pin.visibility}  ${pin.path}`);
  console.log(`assets: pinned ${paths.length} files in ${shown(manifest.file)}; push them before committing it`);
} else if (command === "unpin" && rest.length >= 2) {
  const [dir, ...paths] = rest;
  const manifest = new Manifest(dir!);
  const kept: string[] = [];
  for (const path of paths) {
    const name = normalize(path);
    const pin = manifest.pins.find((p) => p.path === name);
    if (!pin) fail(`${shown(manifest.file)} does not pin ${path}`);
    const file = manifest.at(name);
    // The bytes of a pin stay in the cache; any other bytes exist only here.
    if (existsSync(file)) {
      if (matches(file, pin, false)) rmSync(file);
      else kept.push(shown(file));
    }
    manifest.pins = manifest.pins.filter((p) => p !== pin);
  }
  manifest.write();
  saveStatCache();
  console.log(`assets: unpinned ${paths.length} files in ${shown(manifest.file)}${kept.length ? `; kept, changed since its pin and now untracked: ${kept.join(", ")}` : ""}`);
} else if (command === "push") {
  if (!KEY) fail("set OG_ASSETS_KEY or OG_PLATFORM_DEVELOPMENT_KEY to push (a platform key the store lets write)");
  const all = located(manifests(rest));
  const problems = all.filter(({ pin, path }) => !matches(path, pin, false)).map(({ path }) => `${shown(path)} is not its pin: pin it again or restore it (bun scripts/assets.ts ensure)`);
  if (problems.length) finish(problems, "");
  const stored = await present(all.map((l) => l.pin.sha256));
  problems.push(...exposed(all, stored));
  // Each address once, as public when any pin of it is public.
  const wanted = new Map<string, Located>();
  for (const l of all) if (!wanted.has(l.pin.sha256) || l.pin.visibility === "public") wanted.set(l.pin.sha256, l);
  const puts = [...wanted.values()].filter(({ pin }) => {
    const at = stored.get(pin.sha256);
    return !at || (pin.visibility === "public" && at.visibility === "private");
  });
  await each(puts, async ({ pin, path }) => {
    const response = await fetch(`${storeUrl(pin.sha256)}?visibility=${pin.visibility}`, {
      method: "PUT",
      headers: { authorization: `Bearer ${KEY}`, "content-type": "application/octet-stream", "content-length": String(pin.size) },
      body: readFileSync(path),
    }).catch((e) => ({ ok: false, status: 0, text: async () => String(e) }) as const);
    if (response.ok) console.log(`  ${pin.visibility}  ${shown(path)}`);
    else problems.push(`${shown(path)}: the store answered ${response.status}: ${(await response.text()).slice(0, 300)}`);
  });
  finish(problems, `${all.length} pinned files in the store (${puts.length} uploaded)`);
} else if (command === "on-demand" && rest.length === 3) {
  const [dir, subdir, copy] = rest as [string, string, string];
  const prefix = `${normalize(subdir)}/`;
  const files = new Manifest(dir).pins
    .filter((pin) => pin.delivery === "on-demand" && pin.path.startsWith(prefix))
    .map((pin) => ({ path: pin.path.slice(prefix.length), bytes: pin.size, sha256: pin.sha256, url: storeUrl(pin.sha256) }));
  for (const file of files) rmSync(join(resolve(copy), normalize(file.path)), { force: true });
  writeFileSync(join(resolve(copy), "on-demand.json"), `${JSON.stringify({ files }, null, 2)}\n`);
  console.log(`assets: ${files.length} files of ${shown(join(resolve(dir), subdir))} are installed on demand`);
} else if (command === "status") {
  const problems = located(manifests(rest)).flatMap(({ pin, path }) =>
    !existsSync(path) ? [`${shown(path)}: missing (bun scripts/assets.ts ensure)`] : matches(path, pin) ? [] : [`${shown(path)}: modified (pin it again, or ensure to restore it)`]);
  finish(problems, "every pinned file is its pin");
} else {
  fail("usage: bun scripts/assets.ts ensure [dir...] | verify [dir...] | pin <dir> [--public|--private] <path...> | unpin <dir> <path...> | push [dir...] | status [dir...] | on-demand <dir> <subdir> <copy>");
}
