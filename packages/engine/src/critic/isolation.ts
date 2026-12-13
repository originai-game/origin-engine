import { existsSync, readdirSync, realpathSync } from "node:fs";
import { dirname, isAbsolute, join } from "node:path";

export type Isolation = { engine: string; bun: string; tsrs: string; bwrap?: string };

/** The caller owns a private, stable stage containing only inputs approved for disclosure. */
export function isolated(project: string, config: Isolation, args: string[]) {
  const command = config.bwrap ?? "/usr/bin/bwrap";
  if (![command, project, config.engine, config.bun, config.tsrs].every(isAbsolute)) {
    throw new Error("Isolation requires absolute paths");
  }
  const cli = args.slice();
  const index = cli.indexOf("--project");
  if (index < 0 || cli[index + 1] !== project) throw new Error("Expected the staged --project");
  cli[index + 1] = "/game";

  const sandbox = [
    "--unshare-all", "--unshare-user", "--disable-userns", "--cap-drop", "ALL",
    "--die-with-parent", "--new-session", "--hostname", "critic",
    "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--dir", "/tmp/home",
    "--dir", "/game", "--chdir", "/game",
    "--symlink", "/engine", "/game/node_modules/@origingame/engine",
  ];
  const read = (source: string, target: string) => sandbox.push("--ro-bind", source, target);
  const loader = "/lib64/ld-linux-x86-64.so.2";
  read(loader, loader);
  for (const lib of ["libc.so.6", "libdl.so.2", "libpthread.so.0", "libm.so.6", "libgcc_s.so.1", "libstdc++.so.6"]) {
    const path = `/lib/x86_64-linux-gnu/${lib}`;
    read(path, path);
  }
  read(config.bun, "/bin/bun");
  const tsrs = realpathSync(config.tsrs);
  read(tsrs, "/bin/tsrs");
  // The checker reads declarations beside its real executable. Never mount a host bin directory.
  for (const file of readdirSync(dirname(tsrs))) {
    if (/^lib[.\w-]*\.d\.ts$/.test(file)) read(join(dirname(tsrs), file), `/bin/${file}`);
  }
  for (const path of ["package.json", "src", "types", "vendor/bun-types", "native/og.linux-x64", "native/origin-engine.linux-x64.node"]) {
    read(join(config.engine, path), `/engine/${path}`);
  }
  // The package ships these readers inside engine; in a checkout they live beside it.
  const root = existsSync(join(config.engine, "knowledge")) ? config.engine : dirname(config.engine);
  for (const file of ["project-output.ts", "string-tables.ts"]) {
    read(join(root, "knowledge/scripts", file), `/engine/knowledge/scripts/${file}`);
  }

  // Build a read-only root with separate, disposable output mounts, even for a clean stage.
  const outputs = [".og", "og-out", "dist", "cooked"];
  for (const file of readdirSync(project, { withFileTypes: true })) {
    if (file.name === "node_modules" || outputs.includes(file.name) || file.name === ".git") continue;
    if (!file.isFile() && !file.isDirectory()) throw new Error(`Unexpected staged entry: ${file.name}`);
    read(join(project, file.name), `/game/${file.name}`);
  }
  for (const path of outputs) sandbox.push("--tmpfs", `/game/${path}`);
  sandbox.push("--remount-ro", "/", "--", "/engine/native/og.linux-x64", ...cli);
  const env: Record<string, string> = { PATH: "/bin", HOME: "/tmp/home", OG_ENGINE_PACKAGE: "/engine", OG_TSRS: "/bin/tsrs" };
  return { command, args: sandbox, env };
}
