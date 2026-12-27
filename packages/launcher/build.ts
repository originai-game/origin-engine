// Writes the launcher's installers, install.sh and install.ps1, each
// carrying packages/launcher/og.ts and the minisign verifier it shares with
// the engine (packages/engine/src/node/minisign.ts) whole
// (release.sh publish runs it into the version's directory).
//
//   bun packages/launcher/build.ts <out dir>
//
// Refuses a launcher whose text would end an installer's here-document early,
// and an install.ps1 that is not plain ASCII.

import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const here = import.meta.dir;

export function installers(): { sh: string; ps1: string } {
  const inputs = readFileSync(join(here, "project-inputs.json"), "utf8");
  const launcher = readFileSync(join(here, "og.ts"), "utf8")
    .replace('import projectInputs from "./project-inputs.json";', `const projectInputs = ${inputs.trim()};`);
  const minisign = readFileSync(join(here, "..", "engine", "src", "node", "minisign.ts"), "utf8");
  const project = readFileSync(join(here, "..", "engine", "src", "node", "project-metadata.ts"), "utf8");
  const forBoth = (text: string, what: string) => {
    const lines = text.split("\n");
    if (lines.some((l) => l === `__OG_${what}_END__`)) throw new Error(`${what.toLowerCase()}.ts holds install.sh's here-document delimiter`);
    if (lines.some((l) => l.startsWith("'@"))) throw new Error(`${what.toLowerCase()}.ts holds a line starting '@, which ends install.ps1's here-string`);
    return text.endsWith("\n") ? text : `${text}\n`;
  };
  const launcherBody = forBoth(launcher, "LAUNCHER");
  const minisignBody = forBoth(minisign, "MINISIGN");
  const projectBody = forBoth(project, "PROJECT");
  const fill = (file: string) =>
    readFileSync(join(here, file), "utf8")
      .replace("__OG_LAUNCHER__\n", () => launcherBody)
      .replace("__OG_MINISIGN__\n", () => minisignBody)
      .replace("__OG_PROJECT__\n", () => projectBody);
  const ps1 = fill("install.ps1");
  // It carries no byte order mark (`irm | iex` would run it as a command), and without one Windows PowerShell reads a saved file in the PC's own code page.
  if (/[^\x00-\x7f]/.test(ps1)) throw new Error("install.ps1 must be plain ASCII");
  return { sh: fill("install.sh"), ps1 };
}

if (import.meta.main) {
  const out = resolve(process.argv[2] ?? ".");
  const { sh, ps1 } = installers();
  writeFileSync(join(out, "install.sh"), sh, { mode: 0o755 });
  writeFileSync(join(out, "install.ps1"), ps1);
  process.stdout.write(`launcher: ${join(out, "install.sh")}, ${join(out, "install.ps1")}\n`);
}
