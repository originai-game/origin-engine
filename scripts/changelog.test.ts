// Public release path: real Git ranges, the preserved migration payload, JSON
// consumed by the platform, and the Markdown shipped in release archives.
import { expect, test } from "bun:test";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { execFileSync, spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { AMENDMENTS, CHANGELOG, type Changelog, readLog } from "./changelog.ts";

test("release collects commits once, preserves old notes, and refuses incomplete breaking notes/history", () => {
  const root = mkdtempSync(join(tmpdir(), "og-changelog-"));
  try {
    const git = (...args: string[]) => execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
    const commit = (message: string) => { git("add", "."); git("-c", "commit.gpgsign=false", "commit", "--allow-empty", "-m", message); };
    const run = (script: string, ...args: string[]) => spawnSync(process.execPath, [join(root, "scripts", script), ...args], { cwd: root, encoding: "utf8" });
    const bump = (...args: string[]) => run("release-bump.ts", ...args);
    const notes = (...args: string[]) => run("changelog.ts", "notes", ...args);
    const save = (log: Changelog) => writeFileSync(join(root, CHANGELOG), `${JSON.stringify(log, null, 2)}\n`);
    const empty = () => ({ simulation: "unchanged" as const, breaking: [], added: [], fixed: [] });
    mkdirSync(join(root, "scripts"));
    for (const name of ["changelog.ts", "release-bump.ts"]) copyFileSync(join(import.meta.dir, name), join(root, "scripts", name));
    for (const name of ["engine", "create", "design", "knowledge"]) {
      mkdirSync(join(root, "packages", name), { recursive: true });
      writeFileSync(join(root, "packages", name, "package.json"), JSON.stringify({
        version: "0.9.0",
        ...(name === "engine" ? { optionalDependencies: {
          "@origingame/engine-linux-x64": "0.9.0", "@origingame/engine-darwin-arm64": "0.9.0", "@origingame/engine-win32-x64": "0.9.0",
        }, dependencies: { "@origingame/create-game": "0.9.0" } } : {}),
      }));
    }
    mkdirSync(join(root, "packages/knowledge/scaffold"));
    writeFileSync(join(root, "packages/knowledge/scaffold/origin-engine.json"), '{"engine":{"version":"0.9.0"}}');
    git("init", "-b", "main");
    git("config", "user.name", "Release Test");
    git("config", "user.email", "release@example.invalid");
    save({ unreleased: empty(), versions: [] });
    commit("chore: initial history");
    commit("feat: historical addition already recorded by fragments");
    const preserved = {
      simulation: "changed" as const,
      breaking: [{ member: "og.before", change: "old removal", fix: "write og.after", find: ["og.before"], codemod: { kind: "rename", to: "og.after" } }],
      added: ["historical addition already recorded by fragments"],
      fixed: [{ member: "og.old", summary: "preserved repair" }],
    };
    save({ unreleased: preserved, versions: [] });
    commit("chore: preserve fragments as the commit-notes checkpoint");

    // Authored before release, reachable only after release: do not lose this
    // branch's commit to a timestamp, --first-parent notes walk, or tag heuristic.
    git("checkout", "-b", "late");
    commit("fix: late merged repair\n\nSimulation: changed");
    git("checkout", "main");
    commit("feat(og.tools): new scoped feature");
    commit("feat: new plain feature");
    commit("fix(og.audio): scoped repair");
    commit("fix: plain repair");
    commit('fix(og.old)!: replace old input\n\nBREAKING CHANGE: Write og.new instead.\nEngine-Find: ["og.old"]\nEngine-Codemod: {"kind":"rename","to":"og.new"}\nSimulation: changed');
    commit("chore: tooling only\n\nSimulation: unchanged");
    const before = readFileSync(join(root, CHANGELOG), "utf8");
    expect(bump("--next").stdout.trim()).toBe("0.1.0");
    expect(readFileSync(join(root, CHANGELOG), "utf8")).toBe(before);
    expect(notes().stdout).toContain("*Fix:* Write og.new instead.");
    expect(bump().status).toBe(0);
    expect(bump("--check").status).toBe(0);
    const first = readLog(root).versions[0]!;
    expect(first).toEqual({
      version: "0.1.0", date: new Date().toISOString().slice(0, 10), kind: "minor", simulation: "changed",
      breaking: [...preserved.breaking, { member: "og.old", change: "replace old input", fix: "Write og.new instead.", find: ["og.old"], codemod: { kind: "rename", to: "og.new" } }],
      added: [...preserved.added, { member: "og.tools", summary: "new scoped feature" }, "new plain feature"],
      fixed: [...preserved.fixed, { member: "og.audio", summary: "scoped repair" }, "plain repair"],
    });
    expect(readLog(root).unreleased).toEqual(empty());
    expect(notes("0.1.0").stdout).toContain("**og.before.** old removal *Fix:* write og.after");
    // Rerunning a bump before committing cannot consume preserved notes twice.
    expect(bump().status).toBe(1);
    expect(readLog(root).versions).toEqual([first]);
    commit("chore: release 0.1.0");
    expect(notes().stdout).not.toContain("historical addition");
    expect(notes().stdout).not.toContain("new plain feature");

    git("merge", "--no-gpg-sign", "--no-ff", "late", "-m", "Merge late repair");
    expect(bump("--next").stdout.trim()).toBe("0.1.1");
    expect(bump().status).toBe(0);
    expect(readLog(root).versions[0]).toEqual({ version: "0.1.1", date: first.date, kind: "patch", ...empty(), simulation: "changed", fixed: ["late merged repair"] });
    expect(readLog(root).versions[1]).toEqual(first);
    commit("chore: release 0.1.1");
    commit("refactor(og.next)!: replace next input\n\nBREAKING CHANGE: Write og.current instead.");
    expect(bump("--next").stdout.trim()).toBe("0.1.2");
    expect(bump().status).toBe(0);
    expect(readLog(root).versions[0]).toMatchObject({ version: "0.1.2", kind: "patch", simulation: "unchanged", added: [], fixed: [] });
    expect(JSON.parse(readFileSync(join(root, "packages/engine/package.json"), "utf8")).version).toBe("0.1.2");
    expect(bump("--check").status).toBe(0);
    commit("chore: release 0.1.2");

    // A missing fix, a stray breaking footer, bad metadata, or an ambiguous
    // simulation flag fails the actual release before touching its public JSON.
    const released = readFileSync(join(root, CHANGELOG), "utf8");
    const invalid = [
      "fix(og.bad)!: missing write-this-instead",
      "fix: stray migration\n\nBREAKING CHANGE: Write something else.",
      "fix(og.bad)!: invalid metadata\n\nBREAKING CHANGE: Write something else.\nEngine-Find: {}",
      "fix: bad simulation\n\nSimulation: perhaps",
      "fix: duplicate simulation\n\nSimulation: changed\nSimulation: unchanged",
    ];
    for (const [i, message] of invalid.entries()) {
      if (i === 0) commit(message);
      else git("-c", "commit.gpgsign=false", "commit", "--amend", "--allow-empty", "-m", message);
      const result = bump();
      expect(result.status).toBe(1);
      expect(result.stderr).toContain(git("rev-parse", "HEAD"));
      expect(readFileSync(join(root, CHANGELOG), "utf8")).toBe(released);
    }
    // A landed commit missing its fix is corrected by SHA, not rewritten.
    git("-c", "commit.gpgsign=false", "commit", "--amend", "--allow-empty", "-m", invalid[0]!);
    writeFileSync(join(root, AMENDMENTS), JSON.stringify({ [git("rev-parse", "HEAD")]: ["BREAKING CHANGE: Write og.good instead."] }));
    expect(bump("--next").stdout.trim()).toBe("0.1.3");
    expect(notes().stdout).toContain("**og.bad.** missing write-this-instead *Fix:* Write og.good instead.");
    rmSync(join(root, AMENDMENTS));
    const shallow = join(root, "shallow");
    git("clone", "--depth=1", `file://${root}`, shallow);
    const result = spawnSync(process.execPath, [join(shallow, "scripts/release-bump.ts"), "--next"], { cwd: shallow, encoding: "utf8" });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("fetch --unshallow");
    expect(bump("1.0.0").status).toBe(2);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
