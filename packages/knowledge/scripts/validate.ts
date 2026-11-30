// Checks the platform payload, not generated reference files or prose.
// bun scripts/validate.ts          problems, then pack hashes
// bun scripts/validate.ts --bundle the platform's { files } text bundle

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { defaultRoots, isText, packName, packs, payload, readManifest, sha256, TEMPLATE_SKIP, walk, type PayloadFile, type Roots } from "./lib.ts";

interface Rules {
  payload: { roots: string[] };
  scaffold: {
    pinFile: string;
    distributionFile: string;
    distributionEntry: string[];
    existingOverlays: string[];
  };
}

const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

/** Problems that would break a platform mount or leave scaffold assets unresolved. */
export function validate(roots: Roots = defaultRoots()): string[] {
  const problems: string[] = [];
  const rules: Rules = JSON.parse(readFileSync(join(roots.pkg, "rules/platform.json"), "utf8"));
  const manifest = readManifest(roots.pkg);
  const files = payload(roots);
  const byPath = new Map<string, PayloadFile>();
  const prefix = `game-scaffold/${manifest.overlay}/`;
  for (const f of files) {
    if (!rules.payload.roots.some((r) => f.path.startsWith(`${r}/`))) {
      problems.push(`${f.path}: outside the platform's production paths; fix its mount in knowledge.json`);
    }
    byPath.set(f.path, f);
    if (f.symlink) problems.push(`${f.path}: a symbolic link (${f.source}); the platform bundle takes regular files only`);
    if (!f.path.startsWith(prefix) && !isText(f.bytes)) problems.push(`${f.path}: not UTF-8 text; the platform payload is text only`);
  }

  if (rules.scaffold.existingOverlays.includes(manifest.overlay)) {
    problems.push(`knowledge.json: overlay "${manifest.overlay}" is already a platform scaffold overlay; preparing knowledge would replace it`);
  }
  for (const name of ["og-project.json", "project.ts", "package.json"]) {
    if (!byPath.has(prefix + name)) problems.push(`${prefix}${name}: missing; the scaffold cannot create a project`);
  }
  const engineVersion = JSON.parse(readFileSync(join(roots.engine, "package.json"), "utf8")).version;
  const pinFile = byPath.get(prefix + rules.scaffold.pinFile);
  if (!pinFile) problems.push(`${prefix}${rules.scaffold.pinFile}: missing; the overlay pins its engine there`);
  else {
    const pin = JSON.parse(decoder.decode(pinFile.bytes));
    if (!pin?.distribution) problems.push(`${pinFile.path}: no distribution`);
    if (pin?.engine?.version !== engineVersion) problems.push(`${pinFile.path}: pins engine ${pin?.engine?.version}, packages/engine is ${engineVersion}`);
  }
  const metadata = byPath.get(prefix + "og-project.json");
  if (metadata) {
    const pin = JSON.parse(decoder.decode(metadata.bytes));
    if (pin?.engine !== engineVersion) problems.push(`${metadata.path}: engine ${JSON.stringify(pin?.engine)}, packages/engine is ${engineVersion}`);
  }

  // Binaries are omitted from the text bundle. The platform resolves them
  // from this distribution list and verifies their sizes and digests.
  const distFile = byPath.get(prefix + rules.scaffold.distributionFile);
  const listed = new Map<string, Record<string, unknown>>();
  if (!distFile) problems.push(`${prefix}${rules.scaffold.distributionFile}: missing; scaffold assets cannot be resolved`);
  else {
    const dist = JSON.parse(decoder.decode(distFile.bytes));
    if (!Array.isArray(dist?.files)) problems.push(`${distFile.path}: expected files: [...]`);
    else for (const e of dist.files) {
      if (!e || typeof e !== "object") {
        problems.push(`${distFile.path}: invalid asset entry`);
        continue;
      }
      for (const key of rules.scaffold.distributionEntry) if (!(key in e)) problems.push(`${distFile.path}: ${String(e.path)} has no ${key}`);
      if (typeof e.path !== "string" || !e.path) {
        problems.push(`${distFile.path}: invalid asset path ${String(e.path)}`);
        continue;
      }
      listed.set(e.path, e);
    }
  }
  const binaries = new Map(files.filter(f => f.path.startsWith(prefix) && !isText(f.bytes)).map(f => [f.path.slice(prefix.length), f]));
  for (const [rel, file] of binaries) {
    const entry = listed.get(rel);
    if (!entry) problems.push(`${file.path}: a binary file distribution.json does not list`);
    else if (entry.sha256 !== sha256(file.bytes) || entry.bytes !== file.bytes.length) problems.push(`${file.path}: differs from its distribution.json digest; run \`bun scripts/scaffold.ts --write\` after a deliberate asset change`);
  }
  // The installed scaffold contains only text; its binaries are in the distribution.
  if (roots.template !== join(roots.pkg, "scaffold", "template")) {
    for (const rel of listed.keys()) if (!binaries.has(rel)) problems.push(`${distFile!.path}: lists ${rel}, which the template does not have`);
  }
  return problems;
}

export function bundle(roots: Roots = defaultRoots()): { files: Record<string, string> } {
  const files: Record<string, string> = {};
  for (const f of payload(roots)) if (isText(f.bytes)) files[f.path] = decoder.decode(f.bytes);
  return { files };
}

export { packName, walk, TEMPLATE_SKIP };

if (import.meta.main) {
  const roots = defaultRoots();
  const problems = validate(roots);
  for (const p of problems) process.stderr.write(`${p}\n`);
  if (problems.length) {
    process.stderr.write(`\nengine knowledge: ${problems.length} problem(s).\n`);
    process.exit(1);
  }
  if (process.argv.includes("--bundle")) process.stdout.write(`${JSON.stringify(bundle(roots))}\n`);
  else {
    const hashes = packs(payload(roots));
    process.stdout.write(`engine knowledge valid against the platform rules: ${Object.entries(hashes).map(([n, h]) => `${n} ${h}`).join(", ")}\n`);
  }
}
