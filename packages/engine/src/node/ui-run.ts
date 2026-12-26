// `og inspect ui` and `og preview ui`: a game's
// screens laid out over a matrix of cells (breakpoints × locales ×
// text scale), each cell an engine of its own on the native host driven by
// a command script as `og run --commands` drives one, its UI frame read
// (`og_node_ui_frame`) and its frame captured. `check` runs the checker
// (ui-check.ts) on every cell, merges the findings and keeps every
// measure; it exits 0 when it ran, whatever it found; `preview` writes a
// contact sheet and a JSON index of every cell; `--film` a filmstrip of a
// motion at chosen times.
//
//   bun src/node/ui-run.ts check|preview --entry <bundle> --root <project> --out <dir>
//       [--screen <name>[=<commands>]]... [--show <template, default show:{screen}>]
//       [--all] [--breakpoints desktop,ultrawide,phonePortrait,phoneLandscape,tablet] [--locales game,pseudo,ja,ar]
//       [--scales 100,150] [--high-contrast] [--settle S] [--film <commands> --at t,t,...] [--skin] [--json]
//
// `preview --skin` draws no screen: the painted parts of the game's skin, each
// frame at the sizes that show how it stretches (ui-skin.ts).
//
// Each cell starts the game, so the matrix is as wide as asked: without
// --breakpoints and --locales a screen is one cell, the desktop in the game's
// own locale (what an edit is checked against in the time of a game's start);
// --all is every breakpoint in the game's locale, the pseudo-locale, a CJK and
// a right-to-left one.
//
// A screen's commands are `t:action[:args];...` from the cell's start (a
// bare action is at 0); without a screen the game's first screen is the
// one cell row. The viewport of each breakpoint is set through
// og.ui.previewViewport (the size the kit's `viewport:` command sets), each
// locale by the engine's locale: `pseudo` is og-i18n's pseudo-locale, which
// lengthens og.i18n.t's text and a document's t() and i18n keys alike.

import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { attachRenderer, loadNativeHost, native } from "./index.ts";
import { readProject, readStringTables } from "./project.ts";
import { nativePlatform } from "./platform.ts";
import { encodePng, type Image } from "./png.ts";
import { captureRawFrame } from "./probe-capture.ts";
import { collectPlaytests } from "./playtest-files.ts";
import { beginBundle, createEngine, type Engine, type GameToken } from "../runtime.ts";
import type { RunControl, RunOutput } from "./run.ts";
import { og } from "../index.ts";
import { mount, renderers, untrack } from "../ui/index.ts";
import { skinPages } from "./ui-skin.ts";
import { cellName, checkFrame, formatText, measureFrame, measureScale, mergeFindings, plainText, RULES, screensFromHelp, screensFromPlaytest, type UiCell, type UiFinding, type UiFrameSnapshot, type UiMeasure } from "./ui-check.ts";
import { sheet, type SheetCell } from "./ui-sheet.ts";
import { readNativeUiFrame } from "./ui-frame.ts";

/**
 * The surfaces of the matrix: CSS size, device pixels per CSS pixel, safe area, pointer. Phone and tablet as the
 * kit's `viewport:` command lays them out. A phone and a tablet draw at 2, the floor of the devices they stand for
 * (phones are 2 to 3): drawn at 1, a 12 px label's one-pixel strokes never reach their ink, and contrast measured a
 * grey no phone shows (the coordinator, 2026-11-04). A desktop stays at 1.
 */
export const BREAKPOINTS: Record<string, { width: number; height: number; dpr: number; safeArea: { left: number; top: number; right: number; bottom: number }; coarsePointer: boolean }> = {
  desktop: { width: 1280, height: 720, dpr: 1, safeArea: { left: 0, top: 0, right: 0, bottom: 0 }, coarsePointer: false },
  desktopHd: { width: 1920, height: 1080, dpr: 1, safeArea: { left: 0, top: 0, right: 0, bottom: 0 }, coarsePointer: false },
  ultrawide: { width: 2560, height: 1080, dpr: 1, safeArea: { left: 0, top: 0, right: 0, bottom: 0 }, coarsePointer: false },
  phonePortrait: { width: 390, height: 844, dpr: 2, safeArea: { left: 0, top: 47, right: 0, bottom: 34 }, coarsePointer: true },
  phoneLandscape: { width: 844, height: 390, dpr: 2, safeArea: { left: 47, top: 0, right: 47, bottom: 21 }, coarsePointer: true },
  tablet: { width: 820, height: 1180, dpr: 2, safeArea: { left: 0, top: 24, right: 0, bottom: 20 }, coarsePointer: true },
};

let version = 0;
class UiExit extends Error {
  readonly code: number;
  constructor(code: number) {
    super(`ui exited ${code}`);
    this.code = code;
  }
}

export interface UiRunControl extends RunControl {
  moduleLoaded?: () => void;
  /** Keep the renderer between matrices and reject failed frames before publication. */
  live?: boolean;
}

/** One matrix, with fresh cells and invocation-owned resources. Calls must be sequential. */
export async function runUi(argv: string[], output: RunOutput = process, control: UiRunControl = {}): Promise<number> {
  const cleanup: Array<() => void> = [];
  try {
    return await main(argv, output, control, cleanup);
  } catch (error) {
    if (error instanceof UiExit) return error.code;
    // Bun reads maps lazily; form the stack before removing the cell's copy.
    if (error instanceof Error) void error.stack;
    throw error;
  } finally {
    const errors: unknown[] = [];
    for (const dispose of cleanup.reverse()) {
      try { dispose(); } catch (error) { errors.push(error); }
    }
    if (errors.length > 0) throw new AggregateError(errors, "UI run cleanup failed");
  }
}

/** `t:action;action` → each step timed (a bare action at `at`). */
function timed(commands: string, at = 0): string[] {
  return commands.split(";").map((s) => s.trim()).filter(Boolean).map((s) => (/^\d+(\.\d+)?:/.test(s) ? s.replace(/^(\d+(?:\.\d+)?)/, (t) => String(Number((Number(t) + at).toFixed(4)))) : `${at}:${s}`));
}

interface Cell extends UiCell {
  index: number;
  /** Device pixels per CSS pixel the cell was drawn at (its breakpoint's). */
  dpr: number;
  tier: string;
  commands: string;
  frame: string | null;
  uiFrame: string;
  findings: number;
}

async function main(argv: string[], process: RunOutput, control: UiRunControl, cleanup: Array<() => void>): Promise<number> {
  const mode = argv[0];
  const command = mode === "preview" ? "og preview ui" : "og inspect ui";
  const opt = (name: string) => {
    const i = argv.indexOf(name);
    return i >= 0 ? argv[i + 1] : undefined;
  };
  const opts = (name: string) => argv.flatMap((a, i) => (a === name && argv[i + 1] !== undefined ? [argv[i + 1]!] : []));
  const list = (name: string, d: string) => (opt(name) ?? d).split(",").map((s) => s.trim()).filter(Boolean);
  function fail(reason: string): never {
    process.stderr.write(`${command}: ${reason}\n`);
    throw new UiExit(2);
  }
  function frameFailure(warnings: string[], reason = "the frame failed") {
    if (control.live) fail(reason);
    warnings.push(reason);
  }
  const cancelled = () => { if (control.signal?.aborted) throw new UiExit(130); };
  cancelled();
  if (mode !== "check" && mode !== "preview") fail("usage: bun src/node/ui-run.ts check|preview --entry <bundle> --root <project> --out <dir> [...]");
  const entry = opt("--entry"), root = opt("--root"), out = opt("--out");
  if (!entry || !root || !out) fail("--entry, --root and --out are required");
  const outDir = resolve(out!);
  mkdirSync(join(outDir, "cells"), { recursive: true });
  const project = readProject(root!)?.startup;
  const show = opt("--show") ?? "show:{screen}";
  /** A screen of the matrix: its name, the commands that reach it, and when it is captured (default the settle time). */
  const screens: Array<{ name: string; commands: string; at?: number }> = opts("--screen").map((s) => {
    const eq = s.indexOf("=");
    return eq < 0 ? { name: s, commands: show.replaceAll("{screen}", s) } : { name: s.slice(0, eq), commands: s.slice(eq + 1) };
  });
  // Without --all the matrix is one cell a screen: the desktop in the game's own locale, about a game's start each.
  const whole = argv.includes("--all");
  const bps = list("--breakpoints", whole ? "desktop,ultrawide,phonePortrait,phoneLandscape,tablet" : "desktop");
  for (const b of bps) if (!BREAKPOINTS[b]) fail(`--breakpoints: '${b}' is not one of ${Object.keys(BREAKPOINTS).join(", ")}`);
  // The locales: the game's own, pseudo, then a CJK and a right-to-left one the game has strings for.
  const have = readProject(root!) ? [...new Set(readStringTables(root!).map(t => t.locale))] : [];
  const cjk = have.find((l) => /^(ja|zh|ko)/.test(l)) ?? "ja";
  const rtl = have.find((l) => /^(ar|he|fa|ur)/.test(l)) ?? "ar";
  const locales = list("--locales", whole ? `game,pseudo,${cjk},${rtl}` : "game").map((l) => (l === "game" ? "" : l));
  // The check holds every screen to 200 % text (§15.2) in the game's
  // locale and the pseudo-locale (the longest text: CJK and right to left
  // add no length) unless --scales asks for every cell; a preview draws
  // 100 % unless asked.
  const scalesGiven = opt("--scales") !== undefined;
  const scales = list("--scales", mode === "check" ? "100,150" : "100").map(Number);
  const settle = Number(opt("--settle") ?? 0.8);
  const highContrast = argv.includes("--high-contrast");

  loadNativeHost();
  const extras = native();
  if (typeof extras.og_node_ui_frame !== "function") fail("this native addon has no og_node_ui_frame: rebuild it (packages/engine/scripts/build.sh)");
  if (typeof extras.og_node_resident === "function") {
    extras.og_node_resident(true);
    if (!control.live) cleanup.push(() => extras.og_node_resident?.(false));
  }
  // Each cell runs a fresh copy of the bundle: bun keys file:// modules by path and ignores a query, so one import
  // shared by every cell carried the game's module state over (a kit's dialogue handle from the last cell's engine
  // left every later cell of the screen an empty conversation, measured as passing).
  const leftovers: string[] = [];
  cleanup.push(() => {
    for (const f of leftovers) rmSync(f, { force: true });
  });
  const freshGame = async (): Promise<GameToken> => {
    cancelled();
    beginBundle();
    control.moduleLoaded?.();
    const from = resolve(entry!);
    const copy = from.replace(/(\.[cm]?[jt]s)?$/, (ext) => `.cell-${version++}${ext || ".js"}`);
    copyFileSync(from, copy);
    leftovers.push(copy);
    // bun reads `<module>.map` when a stack is formed: kept until exit, so a cell's errors still name the .ts lines.
    if (existsSync(`${from}.map`)) {
      copyFileSync(`${from}.map`, `${copy}.map`);
      leftovers.push(`${copy}.map`);
    }
    const g = ((await import(pathToFileURL(copy).href)) as { default?: GameToken }).default;
    if (!g) fail(`${entry} has no default export`);
    return g!;
  };

  /** An engine on the game's first tick, drawn at `vp`: it captures the frames asked for and draws no other. What its first screen got wrong goes to `refused`. */
  const boot = async (vp: (typeof BREAKPOINTS)[string], bp: string, locale: string, refused: (reason: string) => void = fail): Promise<{ engine: Engine; tier: string; captures: boolean }> => {
    const game = await freshGame();
    const created = createEngine(game, { root: resolve(root!), deferStart: true, ...(project === undefined ? {} : { project }), ...(locale ? { locale } : {}) });
    if (!created.ok) fail(created.reason);
    const engine = created.value;
    try {
      engine.attachPlatform(nativePlatform());
      const attached = attachRenderer(engine.id, vp.width * vp.dpr, vp.height * vp.dpr);
      if (!attached.ok) fail(attached.reason);
      const started = engine.advance(0);
      if (!started.ok) refused(started.reason);
      og.ui.previewViewport(engine.world, { width: vp.width, height: vp.height, dpr: vp.dpr, safeArea: vp.safeArea, coarsePointer: vp.coarsePointer, highContrast, breakpoint: bp } as never);
      const captures =
        attached.value !== "none" &&
        typeof extras.og_node_capture_only === "function" &&
        typeof extras.og_node_frame_kind === "function" &&
        typeof extras.og_node_render_frame === "function";
      if (captures) {
        extras.og_node_frame_kind(engine.id, "recorded");
        extras.og_node_capture_only(engine.id, true);
      }
      return { engine, tier: attached.value, captures };
    } catch (error) {
      engine.destroy();
      throw error;
    }
  };

  /**
   * Boots one engine for `(bp, locale, steps)` and runs every text-scale variant
   * against the same live engine instance (reusing GPU device, textures, and world state).
   */
  const runSessionVariants = async (
    bp: string,
    locale: string,
    steps: string[],
    targetAt: number,
    variants: ReadonlyArray<{ scale: number }>,
  ): Promise<Array<{ frame: UiFrameSnapshot | null; image: Image | null; plain: string[]; warnings: string[]; tier: string }>> => {
    const vp = BREAKPOINTS[bp]!;
    let engine: Engine | undefined;
    const out: Array<{ frame: UiFrameSnapshot | null; image: Image | null; plain: string[]; warnings: string[]; tier: string }> = [];
    let tier = "none";
    const overflow = /^'[^']+' is laid out \d+ px past the \d+x\d+ screen/;
    try {
      const booted = await boot(vp, bp, locale);
      engine = booted.engine;
      tier = booted.tier;
      const hasL1Capture = booted.captures;

      // Pre-apply the first variant before stepping the scenario script so initial layout matches.
      const first = variants[0];
      if (first && first.scale !== 100) {
        og.ui.configure(engine.world, { textScale: first.scale / 100 } as never);
      }

      const orderedSteps = [...steps].sort((a, b) => parseFloat(a) - parseFloat(b));
      let untilTick = 0;
      if (orderedSteps.length > 0) {
        const report = engine.probe.commands(orderedSteps.join(";")) as { untilTick: number } | null;
        if (!report) fail(`the script is malformed: ${orderedSteps.join(";")}`);
        untilTick = report.untilTick;
      }
      const rate = engine.rate;
      const finalTick = Math.max(untilTick, Math.max(0, Math.round(targetAt * rate)));
      let currentTick = 0;
      const baseWarnings: string[] = [];
      for (let n = 0; n < 6000; n++) {
        if (control.signal && n % 16 === 0) {
          await new Promise<void>((resolve) => setTimeout(resolve, 0));
          cancelled();
        }
        if (currentTick >= finalTick && (orderedSteps.length === 0 || currentTick > 0)) break;
        const a = engine.frame(1000 / engine.rate);
        if (!a.ok) {
          frameFailure(baseWarnings, a.reason ?? undefined);
          break;
        }
        currentTick = a.tick ?? currentTick + 1;
        if (a.quit) break;
        if (currentTick >= finalTick && (a.pending ?? 0) === 0) break;
      }

      const captureSample = (warnings: string[]): { frame: UiFrameSnapshot | null; image: Image | null; plain: string[] } => {
        let image: Image | null = null;
        if (hasL1Capture) {
          const shot = captureRawFrame(engine!, extras, false);
          if (!shot.ok) frameFailure(warnings, shot.reason);
          else image = shot.image;
        }
        const f = readNativeUiFrame(extras.og_node_ui_frame(engine!.id));
        if (!f.ok) warnings.push(`the UI frame: ${f.reason}`);
        for (const l of engine!.takeLog()) {
          if (!l.warning) continue;
          if (f.ok && l.text.startsWith("og.ui: ") && overflow.test(l.text.slice(7))) continue;
          warnings.push(`tick ${l.tick}: ${l.text}`);
        }
        if (f.ok) for (const warning of f.value.warnings) {
          if (overflow.test(warning)) warnings.push(`og.ui: ${warning}`);
        }
        return { frame: f.ok ? f.value : null, image, plain: renderers.get(engine!.id)?.plainParts() ?? [] };
      };

      for (const [idx, variant] of variants.entries()) {
        const warnings = idx === 0 ? [...baseWarnings] : [];
        if (idx > 0) {
          og.ui.configure(engine.world, { textScale: variant.scale / 100 } as never);
          for (let s = 0; s < 2; s++) {
            const a = engine.frame(1000 / engine.rate);
            if (!a.ok) {
              frameFailure(warnings, a.reason ?? undefined);
              break;
            }
          }
        }
        const sampled = captureSample(warnings);
        out.push({ ...sampled, warnings, tier });
      }
      return out;
    } finally {
      engine?.destroy();
    }
  };

  /** Run a cell's script, then read its UI frame and captures (used by --film). */
  const runCell = async (bp: string, locale: string, steps: string[], shots: Array<{ at: number; name: string }>, scale = 100): Promise<{ frame: UiFrameSnapshot | null; images: Map<string, Image>; warnings: string[]; tier: string }> => {
    const vp = BREAKPOINTS[bp]!;
    let engine: Engine | undefined;
    const warnings: string[] = [];
    const images = new Map<string, Image>();
    let tier = "none";
    try {
      const booted = await boot(vp, bp, locale);
      engine = booted.engine;
      tier = booted.tier;
      const hasL1Capture = booted.captures;
      // The player's text size: configure keeps it through the game's own configure calls.
      if (scale !== 100) og.ui.configure(engine.world, { textScale: scale / 100 });
      // Schedule only non-screenshot steps; screenshots draw via L1 captureRawFrame
      // at their exact target ticks with zero GPU renders on intermediate ticks.
      const orderedSteps = [...steps].sort((a, b) => parseFloat(a) - parseFloat(b));
      let untilTick = 0;
      if (orderedSteps.length > 0) {
        const report = engine.probe.commands(orderedSteps.join(";")) as { untilTick: number } | null;
        if (!report) fail(`the script is malformed: ${orderedSteps.join(";")}`);
        untilTick = report.untilTick;
      }
      const rate = engine.rate;
      const scheduled = hasL1Capture
        ? shots
            .map((s) => ({ name: s.name, targetTick: Math.max(0, Math.round(s.at * rate)) }))
            .sort((a, b) => a.targetTick - b.targetTick)
        : [];
      const finalTick = Math.max(untilTick, scheduled.at(-1)?.targetTick ?? 0);
      let currentTick = 0;
      let nextShot = 0;
      // Shots requested at t = 0 with no step commands capture before stepping.
      if (hasL1Capture && nextShot < scheduled.length && scheduled[nextShot]!.targetTick === 0 && orderedSteps.length === 0) {
        const shot = captureRawFrame(engine, extras, false);
        if (!shot.ok) {
          frameFailure(warnings, shot.reason);
        } else {
          while (nextShot < scheduled.length && scheduled[nextShot]!.targetTick === 0) {
            images.set(scheduled[nextShot]!.name, shot.image);
            nextShot++;
          }
        }
      }
      for (let n = 0; n < 6000; n++) {
        if (control.signal && n % 16 === 0) {
          await new Promise<void>((resolve) => setTimeout(resolve, 0));
          cancelled();
        }
        if (hasL1Capture && nextShot < scheduled.length && scheduled[nextShot]!.targetTick <= currentTick + 1) {
          const target = scheduled[nextShot]!.targetTick;
          const stepTick = target > currentTick || (currentTick === 0 && orderedSteps.length > 0);
          const shot = captureRawFrame(engine, extras, stepTick);
          if (!shot.ok) {
            frameFailure(warnings, shot.reason);
            break;
          }
          if (stepTick) currentTick++;
          while (nextShot < scheduled.length && scheduled[nextShot]!.targetTick <= currentTick) {
            images.set(scheduled[nextShot]!.name, shot.image);
            nextShot++;
          }
          if (shot.quit) break;
          if (nextShot >= scheduled.length && currentTick >= finalTick && orderedSteps.length === 0) break;
          continue;
        }
        const a = engine.frame(1000 / engine.rate);
        if (!a.ok) {
          frameFailure(warnings, a.reason ?? undefined);
          break;
        }
        currentTick = a.tick ?? currentTick + 1;
        if (a.quit) break;
        if (nextShot >= scheduled.length && currentTick >= finalTick && (a.pending ?? 0) === 0) break;
      }
      const f = readNativeUiFrame(extras.og_node_ui_frame(engine.id));
      if (!f.ok) warnings.push(`the UI frame: ${f.reason}`);
      const overflow = /^'[^']+' is laid out \d+ px past the \d+x\d+ screen/;
      for (const l of engine.takeLog()) {
        if (!l.warning) continue;
        // Layout warnings in the log are deduplicated history, not the
        // measured frame. Keep other diagnostics even when layout settled.
        if (f.ok && l.text.startsWith("og.ui: ") && overflow.test(l.text.slice(7))) continue;
        warnings.push(`tick ${l.tick}: ${l.text}`);
      }
      if (f.ok) for (const warning of f.value.warnings) {
        if (overflow.test(warning)) warnings.push(`og.ui: ${warning}`);
      }
      return { frame: f.ok ? f.value : null, images, warnings, tier };
    } finally {
      engine?.destroy();
    }
  };

  /** The probe's `help` text (every action with its usage), from a fresh engine. */
  const runHelp = (game: GameToken): string => {
    const created = createEngine(game, { root: resolve(root!), deferStart: true, ...(project === undefined ? {} : { project }) });
    if (!created.ok) fail(created.reason);
    const engine = created.value;
    try {
      engine.attachPlatform(nativePlatform());
      engine.advance(0);
      engine.probe.commands("0:help:help.txt");
      for (let n = 0; n < 4; n++) {
        engine.frame(1000 / engine.rate);
        const help = engine.takeOutputs().find((o) => o.action === "help");
        if (help) return help.data;
      }
      return "";
    } finally {
      engine.destroy();
    }
  };

  // --skin: the game's own skin once it has set it, a page of its painted parts at a time.
  if (argv.includes("--skin")) {
    const notes: string[] = [];
    // A picture that does not load is said of the game's own screen or of the page, and stops neither.
    const note = (reason: string) => { for (const line of reason.split("\n")) if (!notes.includes(line)) notes.push(line); };
    const { engine } = await boot({ ...BREAKPOINTS.desktop!, width: 1600, height: 1000 }, "desktop", "", note);
    try {
      const run = (seconds: number) => {
        for (let n = 0; n < Math.round(seconds * engine.rate); n++) {
          const a = engine.frame(1000 / engine.rate);
          if (!a.ok) note(a.reason ?? "the frame failed");
        }
      };
      run(settle);
      const skin = untrack(() => renderers.get(engine.id)?.skin() ?? null);
      if (!skin) fail("the game gives its interface no skin (setSkin)");
      const { pages, notes: seen } = skinPages(skin!, og.ui.viewport(engine.world));
      notes.push(...seen);
      const sheets: string[] = [];
      for (const [i, page] of pages.entries()) {
        const unmount = mount(engine.world as never, page, {}, { layer: "system" });
        // A part comes in, and its states settle, before it is looked at.
        run(1.5);
        const shot = captureRawFrame(engine, extras, false);
        if (!shot.ok) fail(shot.reason);
        else {
          const file = join(outDir, `skin-${i + 1}.png`);
          writeFileSync(file, encodePng(shot.image));
          sheets.push(file);
        }
        unmount();
      }
      if (argv.includes("--json")) process.stdout.write(JSON.stringify({ sheets, notes }) + "\n");
      else process.stdout.write(`${command}: ${sheets.join(", ")}\n${notes.map((n) => `  ${n}\n`).join("")}  look at each: a stretched ornament, a corner out of shape, an opening off its place\n`);
      return 0;
    } finally {
      engine.destroy();
    }
  }

  // No screen given or declared (og-cli reads project.ts's): the game's
  // show command's enumerated values, else the playtests' screenshots, else
  // the start screen. A bare check sees every screen the project has.
  if (screens.length === 0) {
    const helpGame = await freshGame();
    const found = await defaultScreens(() => runHelp(helpGame), show, opts("--playtest"), () => {
      cancelled();
      control.moduleLoaded?.();
    });
    screens.push(...found.screens);
    process.stderr.write(`${command}: ${screens.length} screen(s) from ${found.from}\n`);
  }
  if (control.live && screens.some(({ name }) => /[/\\]/.test(name))) fail("screen names cannot contain path separators");

  // --film: one run, a frame at each time, as a strip.
  const film = opt("--film");
  if (film !== undefined) {
    const at = list("--at", "0,0.1,0.2,0.3,0.4,0.5").map(Number);
    const bp = bps[0]!;
    const screen = screens[0]!;
    const base = timed(screen.commands);
    const start = Math.max(settle, 0);
    const steps = [...base, ...timed(film, start)];
    const r = await runCell(bp, locales[0] ?? "", steps, at.map((t, i) => ({ at: Number((start + t).toFixed(4)), name: `film-${i}` })), 100);
    const rate = 60;
    const cells: SheetCell[] = at.map((t, i) => ({ image: r.images.get(`film-${i}`) ?? null, lines: [`+${t}S`, `TICK ${Math.round((start + t) * rate)}`] }));
    const img = sheet(cells, at.length, 360, `FILM ${screen.name} ${bp}: ${film}`.slice(0, 120));
    const file = join(outDir, "film.png");
    writeFileSync(file, encodePng(img));
    const uncheckedCount = at.filter((_, i) => !r.images.has(`film-${i}`)).length;
    const index = { film, screen: screen.name, breakpoint: bp, start, tier: r.tier, uncheckedCount, frames: at.map((t, i) => ({ t, tick: Math.round((start + t) * rate), shown: r.images.has(`film-${i}`) })), warnings: r.warnings };
    writeFileSync(join(outDir, "film.json"), JSON.stringify(index, null, 1) + "\n");
    process.stdout.write(argv.includes("--json") ? JSON.stringify({ film: file, index: join(outDir, "film.json"), uncheckedCount }) + "\n" : `${command}: filmstrip ${file}\n`);
    if (uncheckedCount > 0) process.stderr.write(`${command}: ${uncheckedCount} GPU captures unchecked\n`);
    return argv.includes("--require-checked") && uncheckedCount > 0 ? 1 : 0;
  }

  // The matrix: boot one live engine per (screen, breakpoint, locale) and
  // reuse it across all text-scale variants on the resident GPU.
  const cells: Cell[] = [];
  const all: UiFinding[] = [];
  const measures: UiMeasure[] = [];
  /** Each screen's parts in the engine's plain look. */
  const plain: Record<string, string[]> = {};
  const images: Image[] = [];
  const t0 = performance.now();
  for (const screen of screens) for (const bp of bps) for (const locale of locales) {
    const activeScales = scales.filter((scale) => !(scale !== 100 && !scalesGiven && locale !== "" && locale !== "pseudo"));
    const variants: Array<{ scale: number }> = activeScales.map((scale) => ({ scale }));
    if (variants.length === 0) continue;
    const steps = timed(screen.commands);
    const results = await runSessionVariants(bp, locale, steps, screen.at ?? settle, variants);
    let unscaledFrame: UiFrameSnapshot | null = null;
    for (let vi = 0; vi < variants.length; vi++) {
      const { scale } = variants[vi]!;
      const run = results[vi]!;
      const r = { frame: run.frame, image: run.image };
      const cell: UiCell = { screen: screen.name, breakpoint: bp, locale, style: "", layout: "", scale, highContrast };
      const index = cells.length;
      const uiFrame = join("cells", `${index}.uiframe.json`);
      const img = r.image;
      let frame: string | null = null;
      if (img) {
        frame = join("cells", `${index}.png`);
        writeFileSync(join(outDir, frame), encodePng(img));
      }
      let found: UiFinding[] = [];
      if (r.frame) {
        writeFileSync(join(outDir, uiFrame), JSON.stringify(r.frame));
        found = checkFrame(r.frame, cell);
        plain[screen.name] = [...new Set([...(plain[screen.name] ?? []), ...run.plain])].sort();
        measures.push(...measureFrame(r.frame, cell, { image: img }));
        if (scale === 100) unscaledFrame = r.frame;
        else if (unscaledFrame) measures.push(...measureScale(unscaledFrame, r.frame, cell));
      }
      // Each finding's place carries the cell's frame, so a reviewer opens the frame the box is on.
      const size = BREAKPOINTS[bp]!;
      for (const x of found) x.at = (x.at ?? [{ cell: cellName(cell), viewport: [size.width, size.height], rect: null }]).map((a) => ({ ...a, frame: frame ? join(outDir, frame) : null }));
      for (const w of run.warnings) process.stderr.write(`${command}: ${cellName(cell)}: ${w}\n`);
      all.push(...found);
      cells.push({ ...cell, index, dpr: BREAKPOINTS[bp]!.dpr, tier: run.tier, commands: steps.join(";"), frame, uiFrame: r.frame ? uiFrame : "", findings: found.length });
      images.push(img as Image);
    }
  }
  const uncheckedCount = cells.filter((c) => c.frame === null).length;
  if (uncheckedCount > 0) {
    process.stderr.write(`${command}: ${uncheckedCount} GPU captures unchecked\n`);
  }
  const exitCode = argv.includes("--require-checked") && uncheckedCount > 0 ? 1 : 0;
  // What a run of the default matrix left unmeasured, said where its numbers are read.
  const narrow = whole || opt("--breakpoints") !== undefined || opt("--locales") !== undefined ? "" : "; --all: every breakpoint, the pseudo-locale, CJK and right to left";
  const findings = mergeFindings(all);
  const project_ = basename(resolve(root!));
  const rules = RULES.map((r) => (r.kind === "finding" ? { ...r, findings: findings.filter((f) => f.rule === r.id).length } : { ...r, measures: measures.filter((m) => m.measure === r.id).length }));
  // Every cell's frame, so a reader holds a finding's `at` against the frame it was measured on.
  const frames = cells.map((c) => ({ cell: cellName(c), screen: c.screen, breakpoint: c.breakpoint, viewport: [BREAKPOINTS[c.breakpoint]!.width, BREAKPOINTS[c.breakpoint]!.height], frame: c.frame ? join(outDir, c.frame) : null }));
  writeFileSync(join(outDir, "check.json"), JSON.stringify({ project: project_, cells: cells.length, uncheckedCount, plainParts: plain, findings, measures, rules, frames, cellList: cells.map((c) => ({ index: c.index, cell: cellName(c), dpr: c.dpr, frame: c.frame, uiFrame: c.uiFrame })) }, null, 1) + "\n");
  writeFileSync(join(outDir, "check.txt"), formatText(findings, `og inspect ui: ${project_}, ${cells.length} cell(s) (${screens.length} screen(s) × ${bps.length} breakpoint(s) × ${locales.length} locale(s) × ${scales.length} scale(s)${narrow})\n${plainText(plain)}`, measures));
  if (mode === "preview") {
    // One sheet per screen: a row per breakpoint, a column per locale and scale.
    const sheets: string[] = [];
    for (const screen of screens) {
      const mine = cells.filter((c) => c.screen === screen.name);
      const sc: SheetCell[] = mine.map((c) => ({ image: images[c.index] ?? null, flagged: c.findings > 0, lines: [`#${c.index} ${c.breakpoint} ${c.locale || "GAME"}${c.scale !== 100 ? ` ${c.scale}%` : ""}`, `${c.findings} FINDING${c.findings === 1 ? "" : "S"}`] }));
      const img = sheet(sc, locales.length * scales.length, 480, screen.name);
      const file = join(outDir, `sheet-${screen.name}.png`);
      writeFileSync(file, encodePng(img));
      sheets.push(file);
    }
    writeFileSync(join(outDir, "index.json"), JSON.stringify({ project: project_, sheets: sheets.map((s) => basename(s)), axes: { screens: screens.map((s) => s.name), breakpoints: bps, locales: locales.map((l) => l || "game"), scales }, cells: cells.map((c) => ({ ...c, locale: c.locale || "game" })) }, null, 1) + "\n");
    if (argv.includes("--json")) process.stdout.write(JSON.stringify({ sheets, index: join(outDir, "index.json"), cells: cells.length, findings: findings.length, uncheckedCount }) + "\n");
    else process.stdout.write(`${command}: ${cells.length} cell(s) in ${((performance.now() - t0) / 1000).toFixed(1)} s; ${sheets.map((s) => basename(s)).join(", ")}; ${join(outDir, "index.json")}\n`);
    return exitCode;
  }
  if (argv.includes("--json")) process.stdout.write(JSON.stringify({ cells: cells.length, findings, measures: measures.length, plainParts: plain, frames, report: join(outDir, "check.json"), uncheckedCount }) + "\n");
  else process.stdout.write(formatText(findings, `${command}: ${project_}, ${cells.length} cell(s) in ${((performance.now() - t0) / 1000).toFixed(1)} s (${join(outDir, "check.json")})\n${plainText(plain)}`, measures));
  return exitCode;

}

/**
 * The screens a bare `og inspect ui` covers when none are given or declared:
 * the values the game's show action enumerates in its usage (`show:<a|b|c>`,
 * from the probe's help), else each screenshot the playtests take (reached
 * by the steps before it, captured at its time), else the start screen.
 */
async function defaultScreens(help: () => string, show: string, playtests: readonly string[], moduleLoaded?: () => void): Promise<{ screens: Array<{ name: string; commands: string; at?: number }>; from: string }> {
  const listed = screensFromHelp(help(), show);
  if (listed.length > 0) return { screens: listed, from: `the game's ${show.split(":")[0]} command's usage` };
  const out: Array<{ name: string; commands: string; at: number }> = [];
  const seen = new Set<string>();
  for (const file of playtests) {
    moduleLoaded?.();
    try {
      // Each runPlaytest call's script, in order (the second of a file names its screens <file>-2-<shot>).
      const descs = await collectPlaytests(file);
      for (const [i, desc] of descs.entries()) {
        for (const sc of screensFromPlaytest(basename(file).replace(/\.og\.ts$/, "") + (i > 0 ? `-${i + 1}` : ""), desc.commands)) {
          if (seen.has(sc.commands)) continue;
          seen.add(sc.commands);
          out.push(sc);
        }
      }
    } catch {
      continue;
    }
  }
  if (out.length > 0) return { screens: out, from: `the screenshots of ${playtests.length} playtest(s)` };
  return { screens: [{ name: "start", commands: "" }], from: "the start screen (no screen declared in project.ts's screens map, or a show command whose usage lists its screens)" };
}

declare function atob(data: string): string;

if (import.meta.main) process.exit(await runUi(process.argv.slice(2)));
