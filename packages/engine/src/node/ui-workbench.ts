// Isolated shadow project: import fixture modules, never the game's entry/start/server.
import { copyFileSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, join, relative, resolve } from "node:path";
import { readProject, ogBin } from "./project.ts";
import { watchDirs } from "./watch.ts";
import type { WorkbenchEntry } from "../ui/workbench.ts";

const arg = (name: string) => { const at = process.argv.indexOf(name); return at < 0 ? undefined : process.argv[at + 1]; };
const source = resolve(arg("--project") ?? ".");
const og = arg("--og") ?? ogBin();
process.env.OG_BIN = og;
const project = readProject(source);
if (!project) throw new Error("og ui requires a checked project");
const shadow = join(source, ".og", "ui-workbench");
const builtin = process.argv.includes("--builtin");
const skipped = new Set(["node_modules", "target", "cooked", "og-out", "dist"]);
let stamps = new Map<string, string>();
function copy(dir: string, next: Map<string, string>): void {
  for (const name of readdirSync(dir)) {
    if (name.startsWith(".") || skipped.has(name)) continue;
    const from = join(dir, name), stat = lstatSync(from);
    if (stat.isSymbolicLink()) continue;
    if (stat.isDirectory()) { copy(from, next); continue; }
    const key = relative(source, from);
    if (["project.ts", "og-project.json"].includes(key)) continue;
    const stamp = `${stat.size}:${stat.mtimeMs}`;
    next.set(key, stamp);
    if (stamps.get(key) !== stamp) {
      const to = join(shadow, key);
      mkdirSync(dirname(to), { recursive: true });
      copyFileSync(from, to);
    }
  }
}
function write(path: string, value: string): void {
  if (!existsSync(path) || readFileSync(path, "utf8") !== value) writeFileSync(path, value);
}
function sync(): void {
  const next = new Map<string, string>();
  copy(source, next);
  for (const key of stamps.keys()) if (!next.has(key)) rmSync(join(shadow, key), { force: true });
  const changed = next.size !== stamps.size || [...next].some(([key, stamp]) => stamps.get(key) !== stamp);
  stamps = next;
  if (!changed && existsSync(join(shadow, "workbench.ts"))) return;
  const result = spawnSync(og, ["ui", "--project", source, "--list", "--json", ...(builtin ? ["--builtin"] : [])], { encoding: "utf8" });
  if (result.status !== 0) throw new Error(result.stderr || result.stdout);
  const { items: entries } = JSON.parse(result.stdout) as { items: WorkbenchEntry[] };
  const paths = entries.map(e => {
    const path = resolve(source, e.file);
    return path.startsWith(source + "/") ? join(shadow, relative(source, path)) : path;
  });
  const mockPaths = entries.map(e => {
    if (!e.mock_file) return undefined;
    const file = resolve(source, e.mock_file);
    return file.startsWith(source + "/") ? join(shadow, relative(source, file)) : file;
  });
  const imports = paths.map((file, i) => `import * as m${i} from ${JSON.stringify(file)};${mockPaths[i] ? `\nimport * as s${i} from ${JSON.stringify(mockPaths[i])};` : ""}`).join("\n");
  const catalogue = entries.map(({ name, file, mock_file, props, fixtures, mocks }) => ({ name, file, mock_file, props, fixtures, mocks }));
  write(join(shadow, "workbench.ts"), `import {og} from '@origingame/engine';
import {defineWorkbench,startWorkbench} from '@origingame/engine/ui/workbench';
${imports}
defineWorkbench(${JSON.stringify(catalogue)},[${entries.map((_, i) => mockPaths[i] ? `{...m${i},...s${i}}` : `m${i}`).join(",")}]);
export default og.game({start:startWorkbench});\n`);
}
mkdirSync(shadow, { recursive: true });
write(join(shadow, "og-project.json"), readFileSync(join(source, "og-project.json"), "utf8"));
write(join(shadow, "project.ts"), `import {defineProject} from '@origingame/engine/author';
export default defineProject(${JSON.stringify({ name: "UI workbench", id: "ui-workbench", entry: "workbench.ts", create: { form: "2d", lang: project.input.create?.lang ?? ["en"] }, tick: 60, seed: 1 })});\n`);
sync();
watchDirs([source], () => { try { sync(); } catch (error) { console.error(String(error)); } }, { debounceMs: 100 });
const at = process.argv.indexOf("--project");
if (at >= 0) process.argv[at + 1] = shadow;
else process.argv.push("--project", shadow);
process.argv.push("--workbench");
await import("./dev-web.ts");
