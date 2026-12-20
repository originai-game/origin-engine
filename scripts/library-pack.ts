// bun scripts/library-pack.ts <og executable built from this checkout> <new directory>
// Distribute the directory separately. OG_ASSETS_MIRROR=<directory> works
// both for `og library get` and the packaged cook's on-demand CJK fonts.
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const [cli, output] = process.argv.slice(2);
if (!cli || !output) throw new Error("usage: bun scripts/library-pack.ts <og> <new directory>");
const root = resolve(import.meta.dir, "..");
const dest = resolve(output);
if (existsSync(dest)) throw new Error(`${dest} already exists`);
const list = Bun.spawnSync([resolve(cli), "library", "list", "--json"], { cwd: root });
if (list.exitCode !== 0) throw new Error(list.stderr.toString() || list.stdout.toString());
interface Entry { path: string; sha256: string; size: number; source: string; licence: string }
const { files }: { files: Entry[] } = JSON.parse(list.stdout.toString());
const fonts = (await Bun.file(join(root, "templates/og-assets.json")).json()).files
  .filter((pin: { delivery?: string }) => pin.delivery === "on-demand");
mkdirSync(dirname(dest), { recursive: true });
const staging = mkdtempSync(`${dest}.`);
try {
  const add = (path: string, sha256: string, size: number) => {
    const bytes = readFileSync(join(root, path));
    if (bytes.length !== size || createHash("sha256").update(bytes).digest("hex") !== sha256) {
      throw new Error(`${path}: stale or missing pin; ensure assets and rebuild og`);
    }
    const dir = join(staging, "sha256", sha256.slice(0, 2));
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, sha256), bytes);
  };
  for (const file of files) {
    const [base, game, ...rest] = file.path.split("/");
    if (base !== "showcase" || !/^[\w-]+$/.test(game)) throw new Error(file.path);
    const manifest = await Bun.file(join(root, base, game, "og-assets.json")).json();
    const pin = manifest.files.find((p: Entry) => p.path === rest.join("/"));
    if (pin?.visibility !== "public" || pin.licence !== file.licence || pin.source !== file.source || pin.sha256 !== file.sha256) {
      throw new Error(`Rebuild og: catalogue differs from ${file.path}`);
    }
    add(file.path, file.sha256, file.size);
  }
  for (const font of fonts) {
    if (font.visibility !== "public" || !/^styles\/cjk\/Noto(Sans|Serif)SC\[wght\]\.ttf$/.test(font.path)) {
      throw new Error(`Review redistribution terms for ${font.path}`);
    }
    add(`templates/${font.path}`, font.sha256, font.size);
    const license = `OFL-${font.path.split("/").pop().split("[")[0]}.txt`;
    copyFileSync(join(root, "templates/styles/cjk", license), join(staging, license));
  }
  writeFileSync(join(staging, "library.json"), JSON.stringify({ files, fonts }, null, 2) + "\n");
  renameSync(staging, dest);
  console.log(`${files.length} public assets and ${fonts.length} on-demand fonts: ${dest}`);
} finally {
  rmSync(staging, { recursive: true, force: true });
}
