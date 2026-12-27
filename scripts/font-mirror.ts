// bun scripts/font-mirror.ts <new directory>
// Distribute the directory separately: OG_ASSETS_MIRROR=<directory> gives a
// packaged cook its on-demand CJK fonts.
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const output = process.argv[2];
if (!output) throw new Error("usage: bun scripts/font-mirror.ts <new directory>");
const root = resolve(import.meta.dir, "..");
const dest = resolve(output);
if (existsSync(dest)) throw new Error(`${dest} already exists`);
const fonts = (await Bun.file(join(root, "templates/og-assets.json")).json()).files
  .filter((pin: { delivery?: string }) => pin.delivery === "on-demand");
mkdirSync(dirname(dest), { recursive: true });
const staging = mkdtempSync(`${dest}.`);
try {
  for (const font of fonts) {
    if (font.visibility !== "public" || !/^styles\/cjk\/Noto(Sans|Serif)SC\[wght\]\.ttf$/.test(font.path)) {
      throw new Error(`Review redistribution terms for ${font.path}`);
    }
    const bytes = readFileSync(join(root, "templates", font.path));
    if (bytes.length !== font.size || createHash("sha256").update(bytes).digest("hex") !== font.sha256) {
      throw new Error(`templates/${font.path}: stale or missing pin; ensure assets`);
    }
    const dir = join(staging, "sha256", font.sha256.slice(0, 2));
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, font.sha256), bytes);
    const license = `OFL-${font.path.split("/").pop().split("[")[0]}.txt`;
    copyFileSync(join(root, "templates/styles/cjk", license), join(staging, license));
  }
  writeFileSync(join(staging, "fonts.json"), JSON.stringify({ fonts }, null, 2) + "\n");
  renameSync(staging, dest);
  console.log(`${fonts.length} on-demand fonts: ${dest}`);
} finally {
  rmSync(staging, { recursive: true, force: true });
}
