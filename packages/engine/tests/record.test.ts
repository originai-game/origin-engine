import { expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { gpuUnavailable } from "./support/gpu.ts";

const src = fileURLToPath(new URL("../src", import.meta.url));
function play(commands: string, check: (out: string, status: number | null, text: string) => void) {
  const out = mkdtempSync(join(tmpdir(), "og-record-"));
  try {
    const entry = join(out, "game.ts");
    writeFileSync(entry, `import { og } from ${JSON.stringify(join(src, "index.ts"))}; export default og.game({ tick: 60 });`);
    const script = `import { runPlaytest } from ${JSON.stringify(join(src, "node/run-playtest.ts"))};
      const run = await runPlaytest({ runs: 2, commands: ${JSON.stringify(commands)} });
      console.log(JSON.stringify({ files: run.files, hashes: run.hashes }));`;
    const result = spawnSync("bun", ["-e", script], { encoding: "utf8", env: { ...process.env, OG_PLAYTEST_ENTRY: entry, OG_PLAYTEST_OUT: out } });
    check(out, result.status, result.stdout + result.stderr);
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
}

test("record refuses a path outside the playtest and an unbounded capture before rendering", () => {
  for (const [commands, reason] of [
    ["record:start:../clip.mp4:160x90:30;wait:1;record:stop", "one plain filename"],
    ["record:start:clip.mp4:160x90:60;wait:61;record:stop", "at most 60 seconds"],
    ["record:start:a.mp4:160x90:30;wait:1;record:stop;wait:1;record:start:b.mp4:160x90:30;wait:1;record:stop", "one clip a run"],
  ]) {
    play(commands, (_, status, text) => {
      expect(status).not.toBe(0);
      expect(text).toContain(reason);
    });
  }
});

const missingTools = [process.env.OG_FFMPEG || "ffmpeg", "ffprobe"].some((bin) => spawnSync(bin, ["-version"], { encoding: "utf8" }).status !== 0);
test.skipIf(gpuUnavailable || missingTools)("runPlaytest records only the requested interval, ending on the quit tick", () => {
  play("wait:0.1;record:start:clip.mp4:160x90:30;wait:0.1;screenshot:still.png;wait:0.1;record:stop;quit", (out, status, text) => {
    expect(status, text).toBe(0);
    const { files, hashes } = JSON.parse(text);
    expect(files.sort()).toEqual(["clip.mp4", "still.png", "still.shot.json"]);
    expect(hashes).toHaveLength(2);
    expect(hashes[1]).toBe(hashes[0]);
    for (const file of files) expect(existsSync(join(out, "run-1", ".run-2", file))).toBe(false);
    const probe = spawnSync("ffprobe", ["-v", "error", "-show_entries", "stream=codec_name,width,height,r_frame_rate,nb_frames", "-of", "json", join(out, "run-1", "clip.mp4")], { encoding: "utf8" });
    expect(JSON.parse(probe.stdout).streams).toEqual([{ codec_name: "h264", width: 160, height: 90, r_frame_rate: "30/1", nb_frames: "6" }]);
  });
}, 60_000);
