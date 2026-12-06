// A session freezes a run's project by cloning it: clones cost no space, so
// a project past 512 MiB of files (sources plus their cooked bundle) runs.
import { expect, test } from "bun:test";
import { constants, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, truncateSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { freezeInputs } from "../src/node/session-inputs.ts";
import { REJECTED_SESSION_FLAGS, parseSessionRequest } from "../src/node/session.ts";

function clones(dir: string): boolean {
  writeFileSync(join(dir, "probe"), "x");
  try {
    copyFileSync(join(dir, "probe"), join(dir, "probe-clone"), constants.COPYFILE_FICLONE_FORCE);
    return true;
  } catch {
    return false;
  } finally {
    rmSync(join(dir, "probe"), { force: true });
    rmSync(join(dir, "probe-clone"), { force: true });
  }
}

const dir = mkdtempSync(join(tmpdir(), "og-session-inputs-"));
test.skipIf(!clones(dir))("a cloned project past 512 MiB is admitted", () => {
  try {
    const project = join(dir, "project");
    mkdirSync(join(project, "cooked"), { recursive: true });
    const metadata = '{"engine":"0.9.0"}\n';
    writeFileSync(join(project, "og-project.json"), metadata);
    writeFileSync(join(project, "project.ts"), 'import {defineProject} from "@origingame/engine/author"; export default defineProject({name:"clone",id:"clone",entry:"src/main.ts"});\n');
    // Sparse: 600 MiB long, no blocks written.
    writeFileSync(join(project, "cooked", "big.ogb"), "");
    truncateSync(join(project, "cooked", "big.ogb"), 600 * 1024 * 1024);
    const frozen = freezeInputs(["--root", project], dir, join(dir, "runs"));
    try {
      // Beside the project, on its volume, whatever volume the runs directory is on.
      expect(frozen.inputRoot!.startsWith(join(project, ".og", "session-inputs"))).toBe(true);
      expect(readFileSync(join(frozen.inputRoot!, "og-project.json"), "utf8")).toBe(metadata);
    } finally {
      frozen.dispose();
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("freezeInputs freezes and rewrites --commands-file and --content without skipping dist/", () => {
  const work = mkdtempSync(join(tmpdir(), "og-session-freeze-"));
  try {
    const project = join(work, "project");
    mkdirSync(join(project, "dist"), { recursive: true });
    writeFileSync(join(project, "og-project.json"), '{"engine":"0.9.0"}\n');
    writeFileSync(join(project, "dist", "ignored-by-root.txt"), "skip-in-root");

    const commandsFile = join(work, "script.txt");
    writeFileSync(commandsFile, "0:quit\n");

    const contentDir = join(work, "content-root");
    mkdirSync(join(contentDir, "dist"), { recursive: true });
    writeFileSync(join(contentDir, "catalog.json"), '{"v":1}\n');
    writeFileSync(join(contentDir, "dist", "pack.json"), '{"pack":"from-dist"}\n');

    const frozen = freezeInputs(
      ["--root", project, "--commands-file", commandsFile, "--content", contentDir],
      work,
      join(work, "runs"),
    );
    try {
      const cmdIdx = frozen.argv.indexOf("--commands-file");
      const contentIdx = frozen.argv.indexOf("--content");
      expect(cmdIdx).toBeGreaterThanOrEqual(0);
      expect(contentIdx).toBeGreaterThanOrEqual(0);
      const frozenCmd = frozen.argv[cmdIdx + 1]!;
      const frozenContent = frozen.argv[contentIdx + 1]!;
      expect(frozenCmd).not.toBe(commandsFile);
      expect(frozenContent).not.toBe(contentDir);

      // Mutate originals after admission; frozen snapshots must stay intact.
      writeFileSync(commandsFile, "99:mutated\n");
      writeFileSync(join(contentDir, "catalog.json"), '{"v":999}\n');
      writeFileSync(join(contentDir, "dist", "pack.json"), '{"pack":"mutated"}\n');

      expect(readFileSync(frozenCmd, "utf8")).toBe("0:quit\n");
      expect(readFileSync(join(frozenContent, "catalog.json"), "utf8")).toBe('{"v":1}\n');
      expect(readFileSync(join(frozenContent, "dist", "pack.json"), "utf8")).toBe('{"pack":"from-dist"}\n');
      // Project root still omits project's own dist/.
      expect(() => readFileSync(join(frozen.inputRoot!, "dist", "ignored-by-root.txt"), "utf8")).toThrow();
    } finally {
      frozen.dispose();
    }
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

test("REJECTED_SESSION_FLAGS matches crates/og-cli/src/commands/session.rs exactly and rejects requests", () => {
  const here = dirname(fileURLToPath(import.meta.url));
  const rustSource = readFileSync(join(here, "../../../crates/og-cli/src/commands/session.rs"), "utf8");
  const match = /const REJECTED_SESSION_FLAGS:\s*&\[&str\]\s*=\s*&\[([\s\S]*?)\];/.exec(rustSource);
  expect(match).not.toBeNull();
  const rustFlags = [...match![1]!.matchAll(/"([^"]+)"/g)].map((m) => m[1]!);
  expect([...REJECTED_SESSION_FLAGS] as string[]).toEqual(rustFlags);
  expect([...REJECTED_SESSION_FLAGS]).toEqual([
    "--handoff",
    "--port",
    "--project",
    "--realtime",
    "--restore",
    "--room",
    "--shared",
    "--shared-token-file",
    "--trace-append",
    "--watch",
    "--watch-refresh",
  ]);
  for (const flag of REJECTED_SESSION_FLAGS) {
    expect(() =>
      parseSessionRequest({ build: "b", cwd: "/tmp", argv: ["--entry", "a.js", flag], env: {} }),
    ).toThrow(/dedicated process/);
  }
});
