/** Same-input receipts for terminal test work; never a substitute for products. */
import { createHash } from "node:crypto";
import { closeSync, existsSync, openSync, readSync, readFileSync, readdirSync, realpathSync, renameSync, lstatSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { execFileSync } from "node:child_process";

export function fileHash(path: string): string {
  const fd = openSync(path, "r"), digest = createHash("sha256"), chunk = Buffer.alloc(1024 * 1024);
  try {
    let n: number;
    while ((n = readSync(fd, chunk, 0, chunk.length, null))) digest.update(chunk.subarray(0, n));
  } finally { closeSync(fd); }
  return digest.digest("hex");
}
/** Preserve existing receipt keys: sorted keys, Python JSON spacing and ASCII escaping. */
export function receiptJson(value: unknown): string {
  if (Array.isArray(value)) return "[" + value.map(receiptJson).join(", ") + "]";
  if (value && typeof value === "object") return "{" + Object.keys(value).sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b))).map(k => receiptJson(k) + ": " + receiptJson((value as Record<string, unknown>)[k])).join(", ") + "}";
  return JSON.stringify(value).replace(/[\u007f-\uffff]/g, c => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
}
function command(...args: string[]): string {
  return execFileSync(args[0], args.slice(1), { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 10000 }).trim();
}
function adapter(showcase: boolean): string[] | null {
  if (process.platform === "darwin") {
    if (!showcase || process.env.OG_RENDERER === "none" || (process.env.OG_GFX_BACKEND && process.env.OG_GFX_BACKEND !== "metal")) return null;
    const displays = JSON.parse(command("system_profiler", "SPDisplaysDataType", "-json")).SPDisplaysDataType;
    // Single integrated Apple GPU only. A switching Mac may choose a different adapter on resume.
    if (displays?.length !== 1 || !displays[0].sppci_model?.startsWith("Apple M")) return null;
    return ["metal", displays[0].sppci_model, command("sw_vers", "-buildVersion")];
  }
  if (showcase && process.env.OG_RENDERER === "none") return ["none"];
  if (showcase && !existsSync("/dev/dri") && !existsSync("/dev/nvidia0") && !Bun.which("nvidia-smi")) {
    const dir = "/usr/share/vulkan/icd.d";
    const driver = readdirSync(dir).find(name => name.startsWith("lvp_icd.") && name.endsWith(".json"));
    if (!driver || process.env.VK_ICD_FILENAMES || process.env.VK_DRIVER_FILES) return null;
    const manifest = readFileSync(join(dir, driver), "utf8");
    return ["software", manifest, fileHash(JSON.parse(manifest).ICD.library_path)];
  }
  const gpu = command("nvidia-smi", "--query-gpu=name,uuid,driver_version", "--format=csv,noheader").split(/\r?\n/);
  return gpu.length === 1 && gpu[0].startsWith(showcase ? "NVIDIA " : "NVIDIA L4,") ? gpu : null;
}
export function fingerprint(scope: string): string | null {
  const env = process.env;
  const showcase = scope === "showcase";
  const defaultOgBin = env.OG_TARGET_DIR ? resolve(join(env.OG_TARGET_DIR, "debug/og")) : null;
  const customOgBin = Boolean(env.OG_BIN && (!defaultOgBin || resolve(env.OG_BIN) !== defaultOgBin));
  if (!["linux", "darwin"].includes(process.platform) || (!showcase && env.OG_RENDERER === "none") || customOgBin || ["OG_GFX_CAPTURE", "OG_ENGINE_PACKAGE", "OG_NATIVE_ADDON"].some(k => env[k])) return null;
  const run = JSON.parse(readFileSync(join(env.GATE_LOGS!, "run.json"), "utf8"));
  if (run.skipped.length || !run.tree) return null;
  if (showcase) {
    if (!defaultOgBin || run.tree !== env.OG_GATE_TREE) return null;
    // A normal gate can be continued too. --all still never reads receipts.
    delete run.force;
  } else if (!run.force || command("git", "rev-parse", "HEAD^{tree}") !== run.tree || command("git", "status", "--porcelain")) return null;
  const gpu = adapter(showcase);
  if (!gpu) return null;
  const runtime: Record<string, string[]> = {};
  for (const [tool, version] of [["bun", "--revision"], ["rustc", "-vV"], ["cargo", "--version"], ["tsrs", "--version"], ["wasm-bindgen", "--version"]]) {
    if (showcase && tool === "wasm-bindgen") continue;
    const path = Bun.which(tool);
    if (!path) return null;
    runtime[tool] = [realpathSync(path), fileHash(path), command(tool, version)];
  }
  if (scope === "browser") {
    const chrome = realpathSync(command("bun", "-e", 'import {chromePath} from "./packages/engine/tests/web/cdp.ts"; console.log(chromePath())'));
    runtime.chrome = [chrome, fileHash(chrome), command(chrome, "--version")];
  }
  const products: Record<string, string> = {};
  const roots = ["packages/engine/native"];
  if (showcase) {
    products[defaultOgBin!] = fileHash(defaultOgBin!);
    roots.push("packages/engine/src", "packages/engine/types", "packages/engine/motion", "showcase");
  } else roots.push(...readdirSync("packages/engine/dist").filter(n => n.startsWith("web")).sort().map(n => join("packages/engine/dist", n)));
  if (roots.length < 2) return null;
  for (const root of roots) {
    if (realpathSync(root) !== resolve(root) || !statSync(root).isDirectory()) return null;
    for (const name of new Bun.Glob("**/*").scanSync({ cwd: root, dot: true, onlyFiles: false, followSymlinks: false })) {
      if (root === "showcase" && /^[^/]+\/(?:\.og|og-out|dist|node_modules|cooked)(?:\/|$)/.test(name)) continue;
      const path = join(root, name), entry = lstatSync(path);
      if (entry.isSymbolicLink()) return null;
      if (entry.isFile()) products[path] = fileHash(path);
    }
  }
  if (!Object.keys(products).some(n => n.endsWith(".node")) || (!showcase && !Object.keys(products).some(n => n.endsWith(".wasm")))) return null;
  const volatile = new Set(["GATE_LOGS", "OG_GATE_RESUME", "OG_GATE_RAN", "OG_GPU_SLOT", "OG_LOCK_IDENTITIES", "OG_LOCK_OWNER", "OG_ADMISSION_OWNER", "OG_GPU_OWNER", "_", "SHLVL"]);
  if (showcase) for (const k of ["FORCE_ALL", "OG_GATE_ALL"]) volatile.add(k);
  const scratch = join(process.cwd(), ".og/tmp");
  for (const name of ["TMPDIR", "TMP", "TEMP"]) {
    const value = resolve(env[name] ?? "");
    if (dirname(value) === scratch && basename(value).startsWith("run.")) volatile.add(name);
  }
  const boot = process.platform === "darwin" ? command("sysctl", "-n", "kern.bootsessionuuid") : readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();
  if (!boot) return null;
  const inputs = [1, scope, run, process.cwd(), Object.fromEntries(Object.entries(env).filter(([k]) => !volatile.has(k))), runtime, gpu, products, boot];
  return createHash("sha256").update(receiptJson(inputs)).digest("hex");
}
function main(): number {
  const [action, scope, name, key] = process.argv.slice(2);
  if (!["browser", "bun-native", "bun-web", "showcase"].includes(scope)) return 1;
  const logs = process.env.GATE_LOGS!;
  if (action === "result" && scope === "showcase") {
    const line = readFileSync(name, "utf8").trimEnd().split("\n").at(-1)!;
    const { event, ok, check, summary, suites } = JSON.parse(line);
    if (event !== "test" || ok !== true || check?.ok !== true || summary.failed !== 0 || summary.skipped !== 0 || !Array.isArray(suites)) return 1;
    // An interrupt can follow the final file but precede the project receipt.
    if (!suites.length && !(process.env.OG_GATE_PREVIOUS_PLAYTESTS && existsSync(join(process.env.OG_GATE_PLAYTESTS!, "tests")))) return 1;
    if (summary.uncheckedCount > 0 || summary.uncheckedSuites > 0) return 3;
    if (summary.uncheckedCount !== 0 || summary.uncheckedSuites !== 0 || summary.suites !== suites.length || summary.passed !== suites.length) return 1;
    return suites.every(s => s.ok === true && Array.isArray(s.cases) && s.cases.length && s.cases.every(c => c.status === "passed")) ? 0 : 1;
  }
  if (action === "key") {
    const key = fingerprint(scope);
    if (key) console.log(key);
    return 0;
  }
  if (!/^[a-z0-9-]+$/.test(name) || !/^[a-f0-9]{64}$/.test(key)) return 1;
  const relative = `${scope}-${name}.receipt`;
  if (action === "reuse") {
    const source = process.env.OG_GATE_RESUME;
    if (!source || !/^[0-9]+-[0-9]+$/.test(source) || readFileSync(join(dirname(logs), source, relative), "utf8").trim() !== key) return 1;
    console.log(`REUSED ${scope}:${name} from ${source} (exact input receipt)`);
  } else if (action !== "pass") return 1;
  const receipt = join(logs, relative), pending = receipt.replace(/\.receipt$/, ".part");
  writeFileSync(pending, key + "\n");
  renameSync(pending, receipt);
  return 0;
}
if (import.meta.main) {
  try { process.exitCode = main(); } catch { process.exitCode = 1; }
}
