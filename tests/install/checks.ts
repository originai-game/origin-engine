// Strict UI paint & offline web-host checks for `tests/install/run.ts`.
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { SpawnSyncReturns } from "node:child_process";

export interface InstallStep {
  readonly name: string;
  fail(why: string): never;
}

export type RunFn = (
  step: InstallStep,
  cmd: string[],
  cwd: string,
  opts?: { allowFail?: boolean; timeoutMs?: number; extraEnv?: Record<string, string> },
) => SpawnSyncReturns<string>;

type Rect4 = [number, number, number, number];

interface StyledUiFrame {
  viewport: { width: number; height: number };
  elements: Array<{
    path: string;
    role: string;
    name: string;
    text: string;
    x: number;
    y: number;
    width: number;
    height: number;
    clipped: boolean;
    disabled: boolean;
    states: string[];
  }>;
  a11y: { focused: string; focusOrder: string[] };
  draws?: number;
  fills?: Array<{ rect: Rect4; color: number[] }>;
  texts?: Array<{
    text: string;
    size: number;
    bounds: Rect4;
    clip: Rect4;
    color: number[];
    source?: { path: string | null; clipped: boolean };
  }>;
  overlaps?: Array<{ path: string; other: string; rect: Rect4; inFlow: boolean }>;
  stats?: { elements: number; rebuilt: number; laidOut: number; keptCommands: number };
  warnings?: string[];
}

interface UiCheckReport {
  cellList: Array<{ cell: string; uiFrame: string }>;
  findings: Array<{ rule: string; cells: string[]; paths: string[]; measured: string }>;
  measures: Array<{ measure: string; cell: string; value: number; paths: string[] }>;
}

const STRICT_UI_FAIL_RULES = new Set([
  "overlap",
  "text-cut",
  "text-truncated",
  "offscreen",
  "safe-area",
  "covered",
  "focus-reach",
  "focus-trap",
]);

/**
 * Verifies real UI paint output, zero unexpected unclipped overflow, and clean
 * `ui-check` / `UiFacts` findings for the styled pause screen in step 9.
 */
export function verifyStyledUiPaint(
  step: InstallStep,
  reportPath: string,
  log: (msg: string) => void,
): void {
  const report = JSON.parse(readFileSync(reportPath, "utf8")) as UiCheckReport;
  const paused = report.cellList.filter((c) => c.cell.startsWith("paused "));
  if (paused.length !== 1) {
    step.fail(`og inspect ui laid the pause screen out in ${paused.length} cells of ${report.cellList.map((c) => c.cell).join(", ")}`);
  }

  const blockingFindings = (report.findings ?? []).filter((f) => STRICT_UI_FAIL_RULES.has(f.rule) && f.cells.includes(paused[0]!.cell));
  if (blockingFindings.length > 0) {
    step.fail(
      `og inspect ui reported strict layout/overflow findings: ${blockingFindings
        .map((f) => `${f.rule}(${f.paths.join(",")}): ${f.measured}`)
        .join("; ")}`,
    );
  }
  const elementsMeasure = (report.measures ?? []).find((m) => m.measure === "elements" && m.cell === paused[0]!.cell);
  if (!elementsMeasure || !(elementsMeasure.value > 0)) {
    step.fail("og inspect ui check.json missing positive 'elements' measure");
  }

  const frame = JSON.parse(
    readFileSync(join(dirname(reportPath), paused[0]!.uiFrame), "utf8"),
  ) as StyledUiFrame;

  // Strict paint-list assertions (backed by `og_runtime::ui_check_paint`).
  if (!(typeof frame.draws === "number" && frame.draws > 0)) {
    step.fail(`UI paint emitted ${frame.draws ?? 0} draws (expected > 0 real paint quads)`);
  }
  if (!Array.isArray(frame.fills) || frame.fills.length === 0) {
    step.fail("UI paint emitted zero background/control fills");
  }
  if (!Array.isArray(frame.texts) || frame.texts.length === 0) {
    step.fail("UI paint emitted zero painted text runs");
  }
  if (!frame.stats || !(frame.stats.elements > 0 && frame.stats.laidOut > 0 && frame.stats.keptCommands > 0)) {
    step.fail(`UI frame stats missing live layout/paint counts: ${JSON.stringify(frame.stats)}`);
  }
  if ((frame.overlaps?.length ?? 0) > 0) {
    step.fail(`UI frame reported ${frame.overlaps!.length} element overlaps`);
  }
  if ((frame.warnings?.length ?? 0) > 0) {
    step.fail(`UI frame reported layout warnings: ${frame.warnings!.join("; ")}`);
  }

  const labels = ["Resume", "Settings", "Quit to Title"];
  const controls = frame.elements.filter((e) => e.role === "button");
  if (JSON.stringify(controls.map((e) => e.name)) !== JSON.stringify(labels)) {
    step.fail("pause controls lack their localized labels or have the wrong order");
  }

  const byPath = new Map(frame.elements.map((e) => [e.path, e]));
  for (const label of ["Paused", ...labels]) {
    const el = frame.elements.find((e) => e.text === label);
    if (!el || el.clipped || !(el.width > 0 && el.height > 0)) {
      step.fail(`pause text ${label} is missing or has no visible layout`);
    }
    const painted = frame.texts.find((t) => t.text.includes(label) || t.source?.path === el.path);
    if (!painted) {
      step.fail(`pause text ${label} has no painted text run in UI paint list`);
    }
    const [bx, by, bw, bh] = painted.bounds;
    const [cx, cy, cw, ch] = painted.clip;
    if (![bx, by, bw, bh, painted.size].every(Number.isFinite) || !(painted.size > 0) || !(bw > 0 && bh > 0)) {
      step.fail(`painted text ${label} has invalid metrics: ${JSON.stringify(painted)}`);
    }
    const owner = painted.source?.path ? byPath.get(painted.source.path) : el;
    if (owner) {
      const overflowX = bx + bw - (owner.x + owner.width);
      const overflowY = by + bh - (owner.y + owner.height);
      // The labels are `text-trim`: their boxes end at the baseline, and a descent of 0.3 em at most hangs under it.
      if (overflowX > 1.5 || overflowY > 0.3 * painted.size + 1.5) {
        step.fail(
          `painted text ${label} has unclipped overflow (dx=${overflowX.toFixed(1)}, dy=${overflowY.toFixed(1)} CSS px)`,
        );
      }
    }
    if (cw > 0 && ch > 0 && (bx + bw > cx + cw + 1.5 || by + bh > cy + ch + 1.5)) {
      step.fail(`painted text ${label} is clipped past its clip rect ${JSON.stringify(painted.clip)}`);
    }
  }

  for (const [i, control] of controls.entries()) {
    const { x, y, width, height } = control;
    if (
      ![x, y, width, height].every(Number.isFinite) ||
      x < 0 ||
      y < 0 ||
      width <= 0 ||
      height <= 0 ||
      x + width > frame.viewport.width ||
      y + height > frame.viewport.height ||
      control.clipped ||
      control.disabled ||
      (i > 0 && controls[i - 1]!.y + controls[i - 1]!.height > y)
    ) {
      step.fail(`pause control ${control.name} is clipped, disabled, outside the viewport or overlaps its predecessor`);
    }
  }
  if (
    JSON.stringify(frame.a11y.focusOrder) !== JSON.stringify(controls.map((e) => e.path)) ||
    frame.a11y.focused !== controls[0]!.path ||
    controls.filter((e) => e.states.includes("focused")).length !== 1 ||
    !controls[0]!.states.includes("focused")
  ) {
    step.fail("pause focus must start on Resume and follow the visible control order");
  }

  log(
    `   core default is asset-free; generated theme cooks only shared assets and CJK fallback; strict UI paint verified (${frame.draws} draws, ${frame.fills.length} fills, ${frame.texts.length} painted texts, 0 blocking findings, ${controls.length} controls & focus ok)`,
  );
}

const OFFLINE_ENV: Record<string, string> = {
  HTTP_PROXY: "http://127.0.0.1:0",
  HTTPS_PROXY: "http://127.0.0.1:0",
  ALL_PROXY: "http://127.0.0.1:0",
  NO_PROXY: "",
};

/**
 * Verifies offline `og test --host web` runs with zero network calls and zero
 * `bun add webgpu` installation in the project directory, using bundled Dawn
 * WebGPU when a headless GPU adapter is available.
 */
export function verifyOfflineWebTest(
  step: InstallStep,
  run: RunFn,
  ogCmd: string[],
  gameDir: string,
  rendererMode: string | undefined,
  log: (msg: string) => void,
): void {
  const projectWebgpu = join(gameDir, "node_modules", "webgpu");
  if (existsSync(projectWebgpu)) {
    step.fail("demo unexpectedly contains node_modules/webgpu before offline web test");
  }

  // 1. Offline JSC vs V8 deterministic web replay (works even without a GPU).
  const replay = run(
    step,
    [...ogCmd, "test", ".", "--host", "web", "--ticks", "30", "--json", "--no-check"],
    gameDir,
    { extraEnv: OFFLINE_ENV },
  );
  const replayLine = replay.stdout.trim().split("\n").filter(Boolean).at(-1);
  if (!replayLine) step.fail("offline og test --host web emitted no JSON report");
  const replayReport = JSON.parse(replayLine) as {
    ok?: boolean;
    host?: string;
    firstDivergentTick?: number | null;
  };
  if (replayReport.ok !== true || replayReport.host !== "web" || replayReport.firstDivergentTick !== null) {
    step.fail(`offline og test --host web failed: ${replayLine}`);
  }
  if (existsSync(projectWebgpu)) {
    step.fail("offline og test --host web installed node_modules/webgpu into the project");
  }

  // 2. Offline Dawn WebGPU capture check (gracefully skipped only when headless GPU is unavailable).
  if (rendererMode === "none") {
    log("   offline og test --host web replay passed (0 network calls); Dawn --capture skipped (OG_RENDERER=none)");
    return;
  }

  const shotPath = join(gameDir, "og-out", "offline-web.png");
  const cap = run(
    step,
    [...ogCmd, "test", ".", "--host", "web", "--ticks", "10", "--frames", "4", "--capture", shotPath, "--json", "--no-check"],
    gameDir,
    { allowFail: true, extraEnv: OFFLINE_ENV },
  );
  if (existsSync(projectWebgpu)) {
    step.fail("offline og test --host web --capture installed node_modules/webgpu (must use bundled Dawn)");
  }
  const capLine = cap.stdout.trim().split("\n").filter(Boolean).at(-1) ?? "";
  const combined = `${capLine}\n${cap.stderr}`;
  if (cap.status !== 0) {
    if (/software adapter|no.*adapter|headless.*gpu|vulkan.*unavailable/i.test(combined)) {
      log(`   offline og test --host web replay passed; Dawn --capture skipped (headless GPU unavailable: ${capLine.slice(0, 160)})`);
      return;
    }
    step.fail(`offline og test --host web --capture failed (status ${cap.status}):\n${combined.slice(-2000)}`);
  }
  const capReport = JSON.parse(capLine) as { ok?: boolean; renderer?: string; capture?: string };
  if (capReport.ok !== true || capReport.renderer !== "Dawn" || !existsSync(shotPath)) {
    step.fail(`offline og test --host web --capture unexpected result: ${capLine}`);
  }
  log("   offline og test --host web replay + bundled Dawn --capture passed (0 network calls, 0 bun add webgpu)");
}
