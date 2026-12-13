import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, existsSync, linkSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { samples } from "./repair.ts";

/** Author-owned edit sites. A prefix identifies one decimal literal; exact
 * alternatives allow non-numeric changes without executing generated code. */
export type RepairSite = { name: string; file?: string } & (
  { prefix: string; min: number; max: number; integer?: boolean } |
  { match: string; alternatives: string[] }
);
export type Edit = { file: string; name: string; offset: number; before: string; after: string };
export type Span = Omit<Edit, "after"> & ({ alternatives: string[] } | { min: number; max: number; integer?: boolean });

export function locate(read: (file: string) => string, sites: RepairSite[], fallback?: string): Span[] {
  return sites.map(site => {
    const file = site.file ?? fallback;
    if (!file) throw new Error("missing repair file");
    const text = read(file);
    const key = "match" in site ? site.match : site.prefix;
    const index = text.indexOf(key);
    if (!site.name.trim() || !key || index < 0 || index !== text.lastIndexOf(key)) throw new Error(`expected one match for ${site.name}`);
    if ("match" in site) return { file, name: site.name, alternatives: site.alternatives, offset: index, before: key };
    const offset = index + key.length;
    const before = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?(?=$|[\s,;)}\]])/.exec(text.slice(offset))?.[0];
    if (!before || !/[\s:=,(\[]$/.test(key)) throw new Error(`expected decimal literal for ${site.name}`);
    return { ...site, file, offset, before };
  });
}

function order(a: Edit | Span, b: Edit | Span) {
  return a.file === b.file ? b.offset - a.offset : a.file < b.file ? -1 : 1;
}

export function proposals(spans: Span[]) {
  spans.sort(order);
  if (spans.some((s, i) => i && s.file === spans[i - 1].file && s.offset + s.before.length > spans[i - 1].offset)) throw new Error("overlapping edit sites");
  return (base: Edit[]) => {
    const options: Edit[][] = [];
    for (const site of spans) {
      const { file, name, offset, before } = site;
      const previous = base.find(e => e.file === file && e.offset === offset);
      const current = previous?.after ?? before;
      const values = "alternatives" in site ? site.alternatives : samples({ ...site, field: name }, Number(current)).map(String);
      for (const after of new Set(values)) {
        if (after === current || after === before) continue;
        const edits = base.filter(e => e !== previous);
        edits.push({ file, name, offset, before, after });
        options.push(edits.sort(order));
      }
    }
    return options;
  };
}

// Rebuild from author inputs, never a previous trial's generated files. Refuse
// links so staging and publication cannot silently target another project.
export function workspace(project: string) {
  const root = realpathSync(project);
  const ignored = new Set(["node_modules", "cooked", "dist", "og-out"]);
  function snapshot(destination?: string, source = root) {
    const files: [string, string][] = [];
    function visit(dir: string) {
      for (const name of readdirSync(join(source, dir)).sort()) {
        if (name.startsWith(".") || (!dir && ignored.has(name))) continue;
        const rel = dir ? `${dir}/${name}` : name;
        const path = join(source, rel), stat = lstatSync(path);
        if (stat.isDirectory()) {
          if (destination) mkdirSync(join(destination, rel));
          visit(rel);
        } else {
          if (!stat.isFile()) throw new Error(`unsupported project entry: ${rel}`);
          if (destination) copyFileSync(path, join(destination, rel));
          files.push([rel, createHash("sha256").update(readFileSync(destination ? join(destination, rel) : path)).digest("hex")]);
        }
      }
    }
    visit("");
    return createHash("sha256").update(JSON.stringify(files)).digest("hex");
  }
  const identity = snapshot();
  const originals = new Map<string, string>();
  const additions = new Set<string>();
  function read(file: string, create = false) {
    if (!/^(src|content)\/(?:[\w-]+\/)*[\w-][\w.-]*\.tsx?$/.test(file) || /\.(?:d|test|spec|og)\.tsx?$|\/(?:tests?|__tests__)\//.test(file)) throw new Error("expected game source path");
    const target = join(root, file);
    if (create) {
      if (existsSync(target) || realpathSync(dirname(target)) !== dirname(target)) throw new Error("expected a new module in an existing directory");
      additions.add(file);
      originals.set(file, "");
    }
    if (!originals.has(file)) {
      if (realpathSync(target) !== target || !lstatSync(target).isFile()) throw new Error("invalid source file");
      originals.set(file, readFileSync(target, "utf8"));
    }
    return originals.get(file)!;
  }
  function render(edits: Edit[]) {
    const files = new Map<string, string>();
    for (const { file, offset, before, after } of edits) {
      const text = files.get(file) ?? read(file);
      if (text.slice(offset, offset + before.length) !== before) throw new Error("stale edit site");
      files.set(file, text.slice(0, offset) + after + text.slice(offset + before.length));
    }
    return files;
  }
  const stage = mkdtempSync(join(dirname(root), ".og-repair-"));
  function check(id: string) {
    if (id !== identity) throw new Error("project changed during repair");
  }
  return {
    identity, read, stage,
    stagedIdentity: () => snapshot(undefined, stage),
    reset(edits: Edit[]) {
      for (const name of readdirSync(stage)) rmSync(join(stage, name), { recursive: true, force: true });
      check(snapshot(stage));
      for (const [file, text] of render(edits)) writeFileSync(join(stage, file), text);
    },
    finish(edits: Edit[], apply: boolean) {
      const changes = [...render(edits)].map(([file, text]) => {
        const pending = join(stage, file), target = join(root, file);
        if (realpathSync(pending) !== pending || readFileSync(pending, "utf8") !== text) throw new Error("staged source changed");
        return { pending, target, original: read(file), create: additions.has(file) };
      });
      check(snapshot());
      if (!apply) return;
      const backup = mkdtempSync(join(stage, ".backup-"));
      let written = 0;
      try {
        for (const { target, pending, original, create } of changes) {
          if (create) {
            linkSync(pending, target);
            written++;
            continue;
          }
          if (realpathSync(target) !== target || readFileSync(target, "utf8") !== original) throw new Error("project changed during repair");
          copyFileSync(target, join(backup, String(written)));
          chmodSync(pending, lstatSync(target).mode & 0o777);
          renameSync(pending, target);
          written++;
        }
      } catch (error) {
        while (written > 0) {
          written--;
          if (changes[written].create) rmSync(changes[written].target);
          else renameSync(join(backup, String(written)), changes[written].target);
        }
        throw error;
      }
    },
    close() { rmSync(stage, { recursive: true, force: true }); },
  };
}
