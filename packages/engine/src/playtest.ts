// Playtests (`tests/*.og.ts`): bun:test files whose tests run the game.
// `og test` builds the game, then runs each file under `bun test`; inside a
// test, `await runPlaytest({ commands })` plays the command script headless
// through `og run --commands` in fresh processes and resolves to what the
// run wrote, read with `expect` as any other value.
//
// Write properties first: `invariants` are checked after every tick (the
// first failing tick and its value are the failure), the engine's default
// invariants (NaN, ranges, dangling entities, og.WorldBounds) and the game's
// og.assert calls run beside them, and `require` names the og.assert
// sometimes/reachable/each sites the run must see fire. They, the script's
// `expect:` steps and every violation are one assertion of the test:
// `runPlaytest` rejects with each failure, its tick and its value. Keep a
// frame only for what only a frame shows (a look, a layout), inside
// `run.frame`.
//
// Without a renderer (the platform's engine and probe sandboxes carry none;
// `OG_RENDERER=none` makes any machine so) the run is the same run, but a
// `screenshot` writes no PNG: the checks that read a frame go inside
// `run.frame(files, () => ...)`, which runs them with a renderer and
// otherwise reports each file "no renderer, frame unchecked" (never passed;
// `og test` counts it). Reading a frame outside it without a renderer throws
// FrameUnchecked, which fails the test.
//
// Every test of a playtest makes an assertion (`og test` runs them with
// `expect.hasAssertions()`): one that made none fails.
//
//   import { describe, expect, test } from "bun:test";
//   import { runPlaytest } from "@origingame/engine/playtest";
//
//   describe("the trickster", () => {
//     test("spins after S", async () => {
//       const run = await runPlaytest({ commands: "wait:0.5;type:s;wait:2;screenshot:spin.png;dump_entity:trickster:t.json;quit" });
//       expect(run.quit, "the script reached quit").toBe(true);
//       expect(run.json<{ components: Record<string, { speed: number }> }>("t.json").components.Spin!.speed).toBeGreaterThan(0);
//       run.frame("spin.png", () => expect(run.png("spin.png").width, "the frame is 1280 wide").toBe(1280));
//     });
//   });
//
// A tolerance is absolute: `expect(Math.abs(actual - expected)).toBeLessThanOrEqual(tolerance)`
// (`toBeCloseTo` takes decimal places, not a tolerance).

import type { LocalFake } from "./platform-local.ts";

/** What one headless run produced. */
export interface PlaytestRun {
  /** The tick the run ended on. */
  readonly tick: number;
  /** The world hash at the end, hex. */
  readonly hash: string;
  /** The end hash of every run (`PlaytestDesc.runs`), the first being `hash`: equal hashes are a replay that matched. */
  readonly hashes: readonly string[];
  readonly entities: number;
  /** Whether a `quit` step ran. */
  readonly quit: boolean;
  /** The renderer tier (`metal`, `vulkan`, `webgpu`, ..., `none` without a renderer). */
  readonly tier: string;
  /** Whether the run had a renderer: without one (`tier` `none`) a `screenshot` writes no PNG. */
  readonly rendered: boolean;
  /** The screenshots the run took without a renderer, by the file each would have written: frames unchecked. */
  readonly unchecked: readonly string[];
  /** Every file the commands wrote, by its `Output::file_name()` (`smoke.png`, `dump_world-000132.json`). */
  readonly files: readonly string[];
  /** Warnings the command channel and the probe logged, each naming the fix. */
  readonly warnings: readonly string[];
  /** A written JSON output, parsed. Throws when the run wrote no such file. */
  json<T = unknown>(file: string): T;
  /** A written PNG's size. Throws when the run wrote no such file (and, for a screenshot taken without a renderer, a FrameUnchecked: read frames inside `frame`). */
  png(file: string): { width: number; height: number; bytes: number };
  /** A written PNG decoded: its RGBA8 rows, for checks that read pixels (contrast, a colour at a point). Throws as `png` does. */
  pixels(file: string): { width: number; height: number; rgba: Uint8Array };
  /** A written text output. */
  text(file: string): string;
  /** A written WAV (`listen`): its rate, frames, peak and RMS (16-bit PCM read back, both channels). */
  wav(file: string): { rate: number; frames: number; peak: number; rms: number };
  /** The runs of PlaytestDesc.then, in order, each with its own files (empty without `then`). */
  readonly then: readonly PlaytestRun[];
  /** The run's assertions (the probe's `assertions`): violations, sites, buckets and what never fired. */
  readonly assertions: PlaytestAssertions;
  /** The run's frame and GPU pass timings, which PlaytestDesc.budget is held to. */
  readonly timings: PlaytestTimings;
  /** With PlaytestDesc.restart: the world after its tick against a fresh start's; null without it. */
  readonly restart: PlaytestRestart | null;
  /** og.net's shared hash at the end (og.net.hash): the world without this process's session, what lockstep peers compare. */
  readonly netHash: string;
  /** With PlaytestDesc.room: og.net.status at the end (running, the start tick, the seats, the first divergent tick); null outside a room. */
  readonly lockstep: PlaytestLockstep | null;
  /** With PlaytestDesc.room: the room's other processes (peer scripts 1, 2, ...), each with its own files; empty outside a room. */
  readonly peers: readonly PlaytestRun[];
  /**
   * The checks that read frames (`png`, `pixels`): `check`
   * runs when the run had a renderer. Without one it does not run, each of `files` is
   * reported "no renderer, frame unchecked" (never passed), and the test goes on to the
   * checks after it. Every check outside `frame` runs either way.
   */
  frame(files: string | readonly string[], check: () => void): void;
}

/** A timing's median and 95th percentile in milliseconds, over the frames that had it. */
export interface PlaytestPercentiles {
  readonly p50: number;
  readonly p95: number;
  readonly frames: number;
}

/** A perf record line's median, 95th percentile and largest value, over the frames that had it. */
export interface PlaytestSpread extends PlaytestPercentiles {
  readonly max: number;
}

/**
 * The CPU's milliseconds a frame by stage (the perf record's `cpu` lines). `simulation` is the
 * ticks the frame ran (`physics`, `gameSystems`, `engineSystems` and `ui` are within it); the
 * render's `renderSync` (the world copied to the renderer), `renderBuild`, `renderEncode` and
 * `renderSubmit`, and `waitForGpu`, its wait for frame N-2 to finish before it could build, are
 * the render's; `blockingGpuWaits` is every blocking wait for the GPU the frame made, that wait
 * included (readbacks and buffer maps besides). A render stage is null without a renderer.
 */
export interface PlaytestCpuStages {
  readonly simulation: PlaytestSpread | null;
  readonly physics: PlaytestSpread | null;
  readonly gameSystems: PlaytestSpread | null;
  readonly engineSystems: PlaytestSpread | null;
  readonly ui: PlaytestSpread | null;
  readonly renderSync: PlaytestSpread | null;
  readonly renderBuild: PlaytestSpread | null;
  readonly renderEncode: PlaytestSpread | null;
  readonly renderSubmit: PlaytestSpread | null;
  readonly waitForGpu: PlaytestSpread | null;
  readonly blockingGpuWaits: PlaytestSpread | null;
}

/** The renderer's own count of what it holds on the GPU, in bytes: at the run's end, and the largest total seen. Not the driver's figure for the process. */
export interface PlaytestGpuMemory {
  readonly textures: number;
  readonly meshes: number;
  readonly renderTargets: number;
  readonly buffers: number;
  readonly total: number;
  /** The total by what it is for, the largest first. */
  readonly parts: ReadonlyArray<{ readonly name: string; readonly bytes: number }>;
  readonly peakTotal: number;
}

/**
 * A run's timings (`og run --json`'s `timings`), the first five frames left out (they compile
 * pipelines). `frameMs` is each rendered frame's step + render on the CPU (ProbeTimings.frameMs),
 * but the profiler's serial frames (one in thirty, its passes timed alone): the CPU's frame, never
 * the GPU's. `gpuFrameMs` is the GPU's span of the frame from its timestamps; `gpuPasses` each
 * render pass's cost alone on the GPU, from the serial frames (p95: their slowest), and
 * `gpuOverlappedMs` and `gpuIdleMs` the real frame's time with passes running at once and with none. `cpuMs` splits the CPU's frame by stage; `drawCalls` and
 * `triangles` are what each frame drew; `gpuMemory` what the renderer holds. Each is null when the
 * run could not measure it (no renderer, no GPU timestamps, no frame after the first five), and
 * `missing` says why: never 0.
 */
export interface PlaytestTimings {
  readonly frameMs: PlaytestPercentiles | null;
  readonly gpuPasses: ReadonlyArray<{ readonly name: string; readonly p50: number; readonly p95: number }> | null;
  readonly gpuFrameMs: PlaytestSpread | null;
  readonly gpuOverlappedMs: PlaytestSpread | null;
  readonly gpuIdleMs: PlaytestSpread | null;
  readonly cpuMs: PlaytestCpuStages | null;
  readonly drawCalls: PlaytestSpread | null;
  readonly triangles: PlaytestSpread | null;
  readonly gpuMemory: PlaytestGpuMemory | null;
  readonly missing: {
    readonly frameMs?: string;
    readonly gpuPasses?: string;
    readonly gpuFrameMs?: string;
    readonly cpuMs?: string;
    readonly drawCalls?: string;
    readonly gpuMemory?: string;
  };
}

/** A ceiling in milliseconds on a timing's median, its 95th percentile or both. */
export interface PlaytestCeiling {
  readonly p50?: number;
  readonly p95?: number;
}

/**
 * The timings the game holds a playtest to (PlaytestDesc.budget): over a ceiling fails the
 * playtest, naming the timing, its value and the ceiling; a timing the run could not measure (no
 * renderer, no GPU timestamps) is reported unchecked, never passed.
 */
export interface PlaytestBudget {
  /** Each frame's step + render on the CPU. */
  readonly frameMs?: PlaytestCeiling;
  /** A render pass's GPU time, by its name in `timings.gpuPasses` (`main`, `tonemap`), or one part's of it (`main: opaque`). */
  readonly gpuPasses?: Readonly<Record<string, PlaytestCeiling>>;
}

/** PlaytestDesc.restart's result: the world after the restart against a fresh start's. */
export interface PlaytestRestart {
  /** The ticks the run had played when it was compared (a restored world's og.Time may read less). */
  readonly tick: number;
  /** Whether it is a fresh start's world (the clock left out). */
  readonly ok: boolean;
  /** Its structural hash (entities by their spawn-order place, handles through it; ids, the allocator, module state and the clock left out), and the start world's. */
  readonly hash: string;
  readonly startHash: string;
  /** The first difference by entity path, such as `level/hero Health.value is 3, a fresh start's 10` or `entity #7.0 is not in a fresh start`; null when equal. */
  readonly first: string | null;
  /** Module state blocks that could not be read by entity (`<block>: <why>`): not compared, listed in the playtest's `unchecked`, never passed. */
  readonly unchecked: readonly string[];
  /**
   * Each field of PlaytestDesc.restart.keep, with its value at the fresh start and after the restart
   * (per paired entity for a component, its path in `entity`): what the game carried across it.
   */
  readonly kept: ReadonlyArray<{ readonly name: string; readonly entity?: string; readonly start: unknown; readonly now: unknown }>;
  /** og-net's whole restart diff: `{ differs, components, names, entities: { missing, extra }, resources, events, blocks, records, unchecked }`; `records` are the modules' per-entity state that differs (`{ block, entity, record, fields }`, `{ block, global }`). */
  readonly diff: unknown;
}

/** One violated assertion: its first failure. */
export interface PlaytestViolation {
  readonly kind: string;
  /** `game` (og.assert), `default` (from reflection) or `playtest` (an invariant). */
  readonly origin: string;
  readonly name: string;
  readonly location: string;
  readonly tick: number;
  readonly entity?: string | null;
  readonly component?: string | null;
  readonly field?: string | null;
  readonly value: unknown;
  readonly expected: unknown;
  readonly message: string;
  readonly details: unknown;
  readonly failures: number;
}

/** A run's assertion report (IDL `assert.AssertReport`). */
export interface PlaytestAssertions {
  readonly violations: readonly PlaytestViolation[];
  readonly uncovered: ReadonlyArray<{ kind: string; name: string; location: string; key?: string; ran?: boolean }>;
  readonly sites: ReadonlyArray<{ kind: string; origin: string; name: string; location: string; ran: boolean; fired: boolean; firstTick: number | null; failures: number; buckets?: ReadonlyArray<{ key: string; fired: boolean; firstTick: number | null }> }>;
  readonly defaults: { fields: number; ticks: number; values: number; totalMs: number; meanUs: number; maxUs: number };
}

/** og.net.status of a playtest process in a room, at its end. */
export interface PlaytestLockstep {
  readonly running: boolean;
  readonly peer: number | null;
  readonly startTick: number | null;
  readonly players: number | null;
  readonly waits: number;
  /** The first divergent tick, once og.Desync was sent. */
  readonly desync: number | null;
}

/** PlaytestDesc.room: the script's processes play together in one room. */
export interface PlaytestRoom {
  /** How many processes join the room (2 to 16). */
  readonly players: number;
  /** Each process's script by its place (0 is the playtest's own `commands`); a process without one runs `commands`. */
  readonly commands?: readonly string[];
  /** The room's name in the relay (default `playtest`). */
  readonly name?: string;
  /**
   * The tick every process stops at (`og run --ticks`), when the scripts do not end first: their
   * `netHash` there is what lockstep makes equal. Leave it out to end each script by its `quit`
   * (or its last step). A script's steps are on the room's shared ticks once lockstep runs (a
   * peer that takes the authority's snapshot at the start moves to its tick and its steps stay
   * on theirs, a step whose tick it jumped past running at once), so a `quit` or an `expect` at
   * tick t runs at tick t on every peer.
   */
  readonly ticks?: number;
}

/**
 * What reading a screenshot the run took without a renderer throws: the test fails, naming the
 * frame. Put frame checks inside `run.frame`, which reports them unchecked instead.
 */
export class FrameUnchecked extends Error {
  readonly file: string;
  constructor(file: string) {
    super(`${file}: no renderer, frame unchecked`);
    this.name = "FrameUnchecked";
    this.file = file;
  }
}

/** What `runPlaytest` plays: the script and the processes it runs in. */
export interface PlaytestDesc {
  /** `action[:args];...`, as `og run --commands`: each step runs once the one before it is done. End it with `quit`.
   * `wait:5:state:ready==1` holds the steps after it until the expectation holds, for at most 5 seconds;
   * `wait:0.5` alone lets half a second pass; `on:state:depth>0=>screenshot:ford.png` runs a step the
   * tick its expectation holds, beside the steps after it. {@link timeline} writes one from times.
   * Native local video: `record:start:gameplay.mp4:1920x1080:60;wait:10;record:stop;quit`.
   * One silent H.264 MP4 in run.files (ffmpeg with libx264), even dimensions up to 1920x1080
   * matching size if set, 30 or 60 fps, at most 60 simulation seconds (a fifth part, `:<seconds>`, allows up to 600) and under 128 MiB. */
  readonly commands: string;
  /** The replay seed; omitted is GameDesc.seed. */
  readonly seed?: number;
  /** The render target, `WIDTHxHEIGHT` (default 1280x720). */
  readonly size?: string;
  /**
   * `action[:args];...` run once through the command channel after `start`, before the first
   * tick (`og run --setup`), in every process of the playtest: the stand-ins for what a host does
   * around the game, such as `cover:12,12,40,40`, the published page's Back over the play surface
   * (`Viewport.covered`), so the frames lay out as the page's. Not part of `commands`: the
   * published page plays a script without it and covers itself.
   */
  readonly setup?: string;
  /** Run the script this many times with fresh game state (default 1) and report every end hash in `run.hashes`: a determinism check. Each run starts as the first did, from an empty platform store. A resident host may reuse its process, never its world. The files are the first run's. */
  readonly runs?: number;
  /**
   * The host's clock at tick 0, UTC milliseconds (`og run --clock`): og.platform.now and the
   * answers' times start there and move with the ticks, so a playtest is reproducible.
   * Omitted is 1767225600000 (2026-01-01T00:00:00Z).
   */
  readonly clock?: number;
  /**
   * `keep`: the script and its `then` steps answer og.platform from one local store,
   * `<out>/.store/platform.json` (a dot name, which no step's output may take), empty when the
   * playtest starts, so a `then` step sees what the script saved (a relaunch). Each of `runs`
   * replays the script from an empty store of its own, kept the same way. Omitted: each process
   * has its own store in memory.
   */
  readonly store?: "keep";
  /**
   * How the platform services are faked in every process of the playtest (`og run --platform-fake`):
   * the products, each method's outcomes in order (`{ "purchase.buy": ["cancelled", "ok"] }`), the
   * player, friends, invites, notices sent at a tick, and the methods the host lacks. Omitted: every
   * purchase, ad, achievement, identity and share call succeeds.
   */
  readonly platform?: LocalFake;
  /**
   * Game server for playtests of projects with `server.entry`: defaults to an isolated `:memory:`
   * server running on the playtest clock; pass `false` to disable or `{ player, clock }` to override.
   */
  readonly server?: boolean | { readonly player?: string; readonly clock?: number };
  /**
   * The content base og.load.data reads catalogs from in every process of the playtest
   * (`og run --content`): a directory, relative to the project's root. Omitted: a data load
   * fails `unavailable`.
   */
  readonly content?: string;
  /**
   * Play the script in a room: the playtest starts a relay
   * (`og relay`, in its own process) and runs `players` processes at once, each `og run
   * --room ws://127.0.0.1:P/<name>` with its own script (`room.commands[i]`, else `commands`)
   * and its own files. The first is the run; the others are `run.peers`. Every process stops
   * at `room.ticks`, or at its script's `quit`, which lands on one tick of the room for all.
   * `runs` is refused with it; each `then` step relaunches every process at once into a room of
   * its own (`<name>.then-<n>`), each running the step's script, its runs in `run.then[n].peers`;
   * with `store` set to `"keep"`, each place keeps one store across them.
   */
  readonly room?: PlaytestRoom;
  /**
   * Ceilings on the run's timings (`run.timings`), stated by the game: `{ frameMs: { p95: 16.7 } }`.
   * Over one fails the playtest; one the run could not measure is unchecked, never passed:
   * with no renderer or a software one, and `frameMs` on a development build of the engine,
   * whose frame is not the game's.
   */
  readonly budget?: PlaytestBudget;
  /**
   * A restart check: the script restarts the game (presses its Play again, sends its command), and
   * once `at` seconds of ticks have run the world must be a fresh start's after its first tick:
   * the restart runs in the last of those ticks, the new game's first, so both sides ran exactly one
   * tick. A step at `s` seconds runs at the start of the tick after `s` seconds of ticks, so a
   * restart step at `s` is checked with `at` one tick later (`s + 1 / rate`: `wait:2.5;menu` with
   * `at: 2.5 + 1 / 60`). The clock is left out (og.Time and the time scale's elapsed time), and
   * every stamp on it (a field in unit `tick` or `time`) compares by how long ago it was. The
   * comparison is structural: entities paired by name; then an unnamed child (og.Parent) among the
   * unnamed children of its paired parent, in spawn order within its component set, down the tree
   * (never with another parent's child); then the other unnamed ones the same way; an entity handle read through that pairing, an asset handle by what it names (a loaded
   * asset by itself, one made at run time by the call that made it and what it was given, so
   * og.path.create or og.audio.createSynthSound run again by the restart reads the same); every
   * module's state (og.physics bodies, colliders and joints, og.anim layers and foot locks, ...) by
   * its paired entity, the entity allocator left out, so despawning everything and spawning it
   * again is a restart. A different world, or an extra or missing entity, fails the playtest,
   * naming the first difference by entity path.
   */
  readonly restart?: {
    readonly at: number;
    /**
     * The progress the game deliberately carries across a restart, each a field of a component or a
     * resource the world declares (`Run.best`, `Wallet.coins`): left out of the comparison and
     * reported in `run.restart.kept` with both values. A name the world does not declare fails the
     * playtest. The clock is the engine's own and needs no entry.
     */
    readonly keep?: readonly string[];
  };
  /** More fresh runs after the script, in order (a relaunch): their runs are `run.then`. With `room`, every place of the room relaunches at once. */
  readonly then?: readonly PlaytestStep[];
  /**
   * Properties checked after every tick of every process of the playtest, written first: each is
   * an `expect:` form but `region` and `frame` (`state:lives>=0`, `entity:hero:og.Transform.position.y>-5`),
   * run as an `invariant:` step from tick 0. The first tick one fails is a failure naming the tick
   * and the observed value. The engine's default invariants (no NaN, every field inside its
   * min..max, no dangling Entity, og.WorldBounds) and the game's og.assert.always run beside them.
   */
  readonly invariants?: readonly string[];
  /**
   * The og.assert.sometimes, reachable and each sites (by name) the playtest must see fire, in any
   * of its processes (the script, its `then` steps, a room's peers): one that never fired in any
   * fails the playtest. Every other site that never fired is listed as uncovered,
   * never a failure. `each` names a site, all of whose buckets the run saw must hold; `name[key]`
   * names one bucket.
   */
  readonly require?: readonly string[];
}

/** A step and the simulation seconds after the script's start it runs at. */
export type At = readonly [seconds: number, step: string];

/**
 * The script that runs each step at its time, those of one time in the order given: for inputs
 * that overlap or fall on a chosen tick (a combo, a search's trace). A script that plays for a
 * goal waits for what the game does instead (`wait:5:state:ready==1`).
 */
export function timeline(steps: readonly At[]): string {
  // In whole hundred-millionths of a second, so the waits add up to each step's own time.
  const whole = 1e8;
  const out: string[] = [];
  let at = 0;
  for (const [seconds, step] of [...steps].sort((a, b) => a[0] - b[0])) {
    const to = Math.round(seconds * whole);
    if (to > at) {
      out.push(`wait:${((to - at) / whole).toFixed(8).replace(/\.?0+$/, "")}`);
      at = to;
    }
    out.push(step);
    // These take time themselves (a character two ticks), at the default 60 ticks a second.
    const [, action, args = ""] = /^(advance|type):(.*)$/s.exec(step) ?? [];
    if (action !== undefined) at += Math.round(((action === "type" ? 2 * [...args.replace(/\\(.)/gs, "$1")].length : Number(args)) / 60) * whole);
  }
  return out.join(";");
}

/** A later process of a playtest (`PlaytestDesc.then`). */
export interface PlaytestStep {
  /** Its own script, as PlaytestDesc.commands. */
  readonly commands: string;
  /** Its clock at its tick 0, UTC ms; omitted is the playtest's clock. */
  readonly clock?: number;
}

/** The clock a playtest's processes start at when it names none: 2026-01-01T00:00:00Z. */
export const PLAYTEST_CLOCK = 1767225600000;

/**
 * Plays `desc` headless, in fresh processes of the game `og test` built, and resolves to what the
 * first run wrote (its `runs`, `then` steps and room peers beside it). The script's `expect:`
 * steps, `invariants`, `require` and every og.assert violation make one assertion: it rejects
 * with each failure. A run that does not finish rejects too. Call it inside a test of a
 * `tests/*.og.ts` file that `og test` runs; each call is new processes, never a reused world.
 */
export function runPlaytest(desc: PlaytestDesc): Promise<PlaytestRun> {
  // The runner is node code, reached at run time so a game type-checks its playtests without node's declarations.
  const runner = (import.meta as unknown as { url: string }).url.replace(/[^/]*$/, "node/run-playtest.ts");
  return (import(runner) as Promise<{ runPlaytest(desc: PlaytestDesc): Promise<PlaytestRun> }>).then((m) => m.runPlaytest(desc));
}
