// Refreshes rules/platform.json, the platform knowledge rules this package is
// validated against, from an OriginGame platform checkout. It only reads the
// platform; the validator never does, so `bun run test` needs no checkout.
//
//   bun scripts/sync-rules.ts <origingame checkout>
//
// Each rule's `source` names the platform file it is transcribed from.

import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const here = join(import.meta.dir, "..");
const out = join(here, "rules/platform.json");
const args = process.argv.slice(2);
const platform = args.find((a) => !a.startsWith("--"));
if (!platform || args.length !== 1) {
  process.stderr.write("usage: bun scripts/sync-rules.ts <origingame checkout>\n");
  process.exit(2);
}
const knowledge = join(platform, "packages/game-knowledge");
// What this package mounts there itself (scripts/mount.ts) is not a platform
// overlay it could collide with.
const own = JSON.parse(readFileSync(join(here, "knowledge.json"), "utf8")) as { overlay: string };
const overlays = readdirSync(join(knowledge, "production/game-scaffold")).filter((o) => o !== own.overlay).sort();

const rules = {
  about: "The OriginGame platform's knowledge rules, transcribed as data so the package validates without a platform checkout. Refresh with `bun scripts/sync-rules.ts <origingame checkout>`.",
  payload: {
    roots: ["game", "game-scaffold"],
    encoding: "utf-8 (fatal decode, BOM kept)",
    regularFilesOnly: true,
    source: "packages/game-knowledge/scripts/production-bundle.mjs (readProductionBundle)",
  },
  scaffold: {
    pinFile: "origin-engine.json",
    distributionFile: "distribution.json",
    distributionEntry: ["path", "bytes", "sha256", "licence", "source"],
    existingOverlays: overlays,
    source: "packages/game-knowledge/production/game-scaffold/origin-engine/{origin-engine.json,distribution.json}; production/README.md: the payload is UTF-8 text only, binary files are named with digests in distribution.json; engine-owned connections match the exact engine build identity",
  },
};
const text = JSON.stringify(rules, null, 2) + "\n";
writeFileSync(out, text);
process.stdout.write(`wrote rules/platform.json: overlays ${overlays.join(", ")}\n`);
