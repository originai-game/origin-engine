// Native script-only action. Only the command line chooses a destination;
// the probe's scheduled callbacks determine the actual capture boundaries.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, renameSync, rmSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { boundHost, registerCommand, type Result } from "../runtime.ts";
import { decodeWire } from "../runtime/wire.ts";
import type { CommandStep } from "../../types/index.d.ts";
import type { NativeRenderFrame } from "../../types/internal.d.ts";

const maxBytes = 128 * 1024 * 1024;
/** The longest clip, unless `record:start` gives its own most. */
const usualSeconds = 60;
const maxSeconds = 600;

function encoder(out: string, size: string, fps: number, seconds: number) {
  // The rate at which the whole clip still fits: rain and grain at crf 18 pass it within half a minute. The encoder's
  // buffer holds two seconds more.
  const kbits = Math.floor((maxBytes * 8 * 0.9) / 1000 / (seconds + 2));
  mkdirSync(out, { recursive: true });
  const temp = mkdtempSync(join(out, ".record-"));
  const file = join(temp, "clip.mp4");
  const ffmpeg = spawn(process.env.OG_FFMPEG || "ffmpeg", [
    "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", size, "-framerate", String(fps), "-i", "pipe:0",
    "-an", "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-maxrate", `${kbits}k`, "-bufsize", `${kbits * 2}k`, "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-fs", String(maxBytes), file,
  ], { stdio: ["pipe", "ignore", "inherit"] });
  const input = ffmpeg.stdin!;
  let failure: Error | undefined;
  input.on("error", (err) => { failure = err; });
  const closed = new Promise<number | null>((done) => {
    ffmpeg.on("error", (err) => { failure = err; done(null); });
    ffmpeg.once("close", done);
  });
  const failed = (reason: unknown) => new Error(`record: ffmpeg failed (${failure?.message ?? reason}); check OG_FFMPEG, libx264 and the 128 MiB limit`);
  return {
    async write(bytes: Uint8Array) {
      // Wait for the pipe to consume each readback, even on a slow CPU encoder.
      await new Promise<void>((done, reject) => {
        input.write(bytes, (err) => err ? reject(failed(err)) : done());
      });
    },
    async finish(path: string) {
      input.end();
      const code = await closed;
      if (failure || code !== 0) throw failed(code);
      if (statSync(file).size >= maxBytes) throw new Error("record: video reached 128 MiB");
      renameSync(file, path);
    },
    dispose() {
      if (ffmpeg.exitCode === null) ffmpeg.kill();
      rmSync(temp, { recursive: true, force: true });
    },
  };
}

export function recording(script: string, out: string, encode = true) {
  if (!script.includes("record")) return;
  const parsed = decodeWire<Result<CommandStep[]>>(boundHost()!.abi.og_commands_parse(script));
  if (!parsed.ok) throw new Error(parsed.reason);
  const all = parsed.value;
  const steps = all.filter((s) => s.action === "record");
  if (!steps.length) return;
  const [start, stop] = steps;
  const [verb, name, size, frequency, seconds] = start.args;
  const match = /^(\d+)x(\d+)$/.exec(size);
  const width = Number(match?.[1]);
  const height = Number(match?.[2]);
  const fps = Number(frequency);
  const most = seconds === undefined ? usualSeconds : Number(seconds);
  if (steps.length > 2) throw new Error("record: one clip a run; record another in its own run");
  if (steps.length !== 2 || verb !== "start" || ![4, 5].includes(start.args.length) || stop.args.length !== 1 || stop.args[0] !== "stop" ||
      !/^[a-zA-Z0-9_-][a-zA-Z0-9_.-]*\.mp4$/.test(name) || !(width >= 2 && width <= 1920 && height >= 2 && height <= 1080) ||
      width % 2 || height % 2 || ![30, 60].includes(fps) || !(most > 0 && most <= maxSeconds)) {
    throw new Error("record: use record:start:gameplay.mp4:1920x1080:60;wait:10;record:stop (one plain filename, even dimensions up to 1920x1080, 30 or 60 fps, then `:<seconds>` for a clip that may pass 60, up to 600)");
  }
  // What passes between the two: the waits for time, and at most the waits for something to hold.
  const waits = all.slice(all.indexOf(start), all.indexOf(stop)).filter((s) => s.action === "wait");
  const sum = (some: CommandStep[]) => some.reduce((total, s) => total + (Number(s.args[0]) || 0), 0);
  if (sum(waits.filter((s) => s.args.length === 1)) > most) throw new Error(`record: this clip is at most ${most} seconds; the waits between record:start and record:stop are longer`);
  // `go` and `play` take as long as they take.
  const bounded = all.slice(all.indexOf(start), all.indexOf(stop)).every((s) => s.action !== "go" && s.action !== "play");
  const longest = (bounded && Math.min(sum(waits), most)) || most;
  const path = resolve(out, name);
  let active = false;
  let stopped = false;
  let ticks = 0;
  let frames = 0;
  // Started with the run, so ffmpeg's launch is not inside a recorded frame's interval (none without `encode`).
  const video = encode ? encoder(out, size, fps, longest) : undefined;
  // The time frames waited on the encoder: a headless run's frame interval includes it.
  let waitMs = 0;
  let waitMaxMs = 0;
  const registered = registerCommand("record", (_world: unknown, args: string[]) => {
    if (args[0] === "start") active = true;
    if (args[0] === "stop") stopped = true;
  }, { usage: "record:start:file.mp4:WxH:fps[:most seconds] | record:stop", doc: "Record a native fixed-step run as H.264 MP4." });
  if (!registered.ok) throw new Error(registered.reason);
  return {
    width, height, path,
    async frame(count: number, rate: number, read: () => NativeRenderFrame) {
      if (!active || stopped || !count) return;
      if (count !== 1) throw new Error("record: expected one fixed step per rendered frame");
      if (++ticks > most * rate) throw new Error(`record: duration exceeded ${most} seconds`);
      // Sample [start, stop) on the simulation clock, including games whose
      // tick rate is not a multiple of the video frame rate.
      if (frames * rate >= ticks * fps) return;
      const image = read();
      if (image.width !== width || image.height !== height) throw new Error(`record: expected ${size}, got ${image.width}x${image.height}`);
      if (!video) throw new Error("record: this run records nothing");
      const started = performance.now();
      while (frames * rate < ticks * fps) {
        await video.write(image.rgba);
        frames++;
      }
      const waited = performance.now() - started;
      waitMs += waited;
      waitMaxMs = Math.max(waitMaxMs, waited);
    },
    /** The total and the longest time one frame waited on the encoder, in milliseconds. */
    waited() { return { waitMs, waitMaxMs }; },
    async finish() {
      if (!video || !frames || !stopped) throw new Error("record: expected at least one frame and record:stop before quit");
      await video.finish(path);
    },
    dispose() { video?.dispose(); },
  };
}
