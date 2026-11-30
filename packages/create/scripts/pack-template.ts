// The skeleton is tracked in template/. Styles, fonts, and the look catalogue
// live once in @origingame/engine beside create/ (never duplicated here).
// Project-owned gameplay kits are packed beside the creator.
import { cpSync, lstatSync, rmSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { TEMPLATE_SKIP } from "../../knowledge/scripts/lib.ts";

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
const filter = (path: string) => !TEMPLATE_SKIP.has(basename(path)) && !lstatSync(path).isSymbolicLink();

const kitsTarget = join(pkg, "kits");
rmSync(kitsTarget, { recursive: true, force: true });
cpSync(join(pkg, "../../templates/kits"), kitsTarget, { recursive: true, filter });
console.log(`pack-template: templates/kits -> ${kitsTarget}`);
