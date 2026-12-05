// Installs the Archive's effects: each pack in lib/volumes.ts is added with
// `og add vfx` to a scratch game, then only the effects the game shows (and
// every declaration and raw file they reference, with the pack's
// extension.json and assets.json) are copied under content/vfx/<pack>/ and
// assets/vfx/<pack>/. Raw files are then pinned with
// `bun scripts/assets.ts pin` like every other asset.
//
//   bun tools/packs.ts [--scratch <dir>]   a dir that already holds g-<pack>/ games skips their og add
import { $ } from "bun";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { STORY_EFFECTS, VOLUMES } from "../lib/volumes.ts";

const game = resolve(import.meta.dir, "..");
const repo = resolve(game, "..", "..");
const args = process.argv.slice(2);
const scratch = args.includes("--scratch") ? resolve(args[args.indexOf("--scratch") + 1]!) : join(game, ".og", "packs");
mkdirSync(scratch, { recursive: true });

const roots = new Map<string, Set<string>>();
for (const v of VOLUMES) roots.set(v.pack, new Set(v.exhibits.map((x) => x.id)));
for (const s of STORY_EFFECTS) {
  const [pack, id] = s.split("/", 2) as [string, string];
  (roots.get(pack) ?? roots.set(pack, new Set()).get(pack)!).add(id);
}

const REF = /ref\(\s*["']base\/([^"'#]+)(?:#[^"']*)?["']\s*\)|"\$ogRef":\s*"base\/([^"#]+)(?:#[^"]*)?"/g;
const SOURCE = /["']?source["']?\s*:\s*["'](assets\/[^"']+)["']/g;

for (const [pack, ids] of roots) {
  const dir = join(scratch, `g-${pack}`);
  if (!existsSync(join(dir, "content", "vfx", pack))) {
    rmSync(dir, { recursive: true, force: true });
    await $`og create ${dir} --name ${`g-${pack}`} --form 3d --no-prompt`.quiet();
    const src = existsSync(join(repo, "packages", "vfx-packs", pack)) ? join(repo, "packages", "vfx-packs", pack) : pack;
    await $`og add vfx ${src} --project .`.cwd(dir).quiet();
  }
  rmSync(join(game, "content", "vfx", pack), { recursive: true, force: true });
  rmSync(join(game, "assets", "vfx", pack), { recursive: true, force: true });
  const seen = new Set<string>();
  const files = new Set<string>([join("assets", "vfx", pack, "extension.json"), join("assets", "vfx", pack, "assets.json")]);
  const queue = [...ids].map((id) => `vfx/${pack}/${id}`);
  while (queue.length) {
    const id = queue.pop()!;
    if (seen.has(id)) continue;
    seen.add(id);
    const file = join("content", `${id}.ts`);
    if (!existsSync(join(dir, file))) throw new Error(`${pack}: no ${file} (from ${[...ids].join(", ")})`);
    files.add(file);
    const text = readFileSync(join(dir, file), "utf8");
    for (const m of text.matchAll(REF)) queue.push(m[1] ?? m[2]!);
    for (const m of text.matchAll(SOURCE)) files.add(m[1]!);
  }
  for (const f of files) {
    if (!existsSync(join(dir, f))) throw new Error(`${pack}: ${f} is referenced but missing`);
    mkdirSync(dirname(join(game, f)), { recursive: true });
    cpSync(join(dir, f), join(game, f));
  }
  console.log(`${pack}: ${ids.size} effects, ${seen.size} declarations, ${files.size - seen.size} raw files`);
}

// The scenes stream these packs' textures and sheets (lib/streams.ts).
await $`bun ${join(game, "tools", "streams.ts")}`;
