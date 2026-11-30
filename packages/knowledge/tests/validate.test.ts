// Public platform payload and binary asset resolution, without generated
// wiki, presets or API/type outputs.

import { afterAll, expect, test } from "bun:test";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { defaultRoots, payload, packs, sha256, type Roots } from "../scripts/lib.ts";
import { validate } from "../scripts/validate.ts";

const temps: string[] = [];
afterAll(() => {
  for (const t of temps) rmSync(t, { recursive: true, force: true });
});

const real = defaultRoots();

function copy(): Roots {
  const dir = mkdtempSync(join(tmpdir(), "og-knowledge-"));
  temps.push(dir);
  const roots = { pkg: join(dir, "knowledge"), template: join(dir, "template"), engine: join(dir, "engine") };
  for (const path of ["knowledge.json", "rules", "scaffold", "vfx"]) {
    cpSync(join(real.pkg, path), join(roots.pkg, path), { recursive: true });
  }
  cpSync(real.template, roots.template, { recursive: true, filter: (s) => !/\/(cooked|dist|node_modules)(\/|$)/.test(s) });
  cpSync(join(real.engine, "package.json"), join(roots.engine, "package.json"));
  return roots;
}

test("the platform payload is valid and hashes only the pack whose bytes changed", () => {
  expect(validate(real)).toEqual([]);
  // The catalogue adds a game pack beside the scaffold; no skills are shipped.
  const files = payload(real);
  const hashes = packs(files);
  expect(Object.keys(hashes)).toEqual(["game", "scaffold:origin-engine-ts"]);
  expect(files.filter(f => f.path.startsWith("game/")).map(f => f.path)).toEqual(["game/vfx/catalogue.json"]);
  const changed = packs(files.map(f => f.path === "game/vfx/catalogue.json" ? { ...f, bytes: new TextEncoder().encode("[]\n") } : f));
  expect(changed.game).not.toBe(hashes.game);
  expect(changed["scaffold:origin-engine-ts"]).toBe(hashes["scaffold:origin-engine-ts"]);
  const roots = copy();
  rmSync(join(roots.pkg, "vfx/catalogue.json"));
  expect(() => payload(roots)).toThrow("missing payload source");
});

test("scaffold binary assets must be resolvable with the advertised digest", () => {
  const roots = copy();
  expect(validate(roots)).toEqual([]);
  const file = join(roots.template, "asset.bin");
  writeFileSync(file, new Uint8Array([0, 1, 2]));
  expect(validate(roots).some(p => p.includes("asset.bin: a binary file distribution.json does not list"))).toBe(true);
  const path = join(roots.pkg, "scaffold/distribution.json");
  const dist = JSON.parse(readFileSync(path, "utf8"));
  dist.files.push({ path: "asset.bin", bytes: 3, sha256: "wrong", licence: "test", source: "test" });
  writeFileSync(path, JSON.stringify(dist));
  expect(validate(roots).some(p => p.includes("asset.bin: differs from its distribution.json digest"))).toBe(true);
  dist.files.at(-1).sha256 = sha256(readFileSync(file));
  writeFileSync(path, JSON.stringify(dist));
  expect(validate(roots)).toEqual([]);
  rmSync(file);
  expect(validate(roots).some(p => p.includes("lists asset.bin, which the template does not have"))).toBe(true);
});
