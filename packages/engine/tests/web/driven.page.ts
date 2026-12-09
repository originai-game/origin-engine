// The page of the browser tests that drive an exported game
// (playtest-frames.ts, a11y.ts, autoplay.ts, motion-ticks.ts,
// video-alpha.ts): the export's engine Worker (game.js, origin-engine.js and
// .wasm, cooked/, basis/ of an `og build` directory served under /game/) on
// the harness's canvas, with no gate and no clock: the harness drives it as
// `og run --commands` does natively, one `frame` of one tick at a time,
// through `globalThis.__og_shell__`.
import { Shell } from "../../src/web/shell.ts";

const params = new URLSearchParams(location.search);
const lines: string[] = [];
(globalThis as Record<string, unknown>)["__og_log__"] = lines;
const at = (path: string) => new URL(`/game/${path}`, location.href).href;
try {
  const canvas = document.querySelector("canvas")!;
  const shell = await Shell.start({
    canvas,
    // ?worker=: another module of the export that imports game.js (motion-ticks.ts's).
    worker: new Worker(at(params.get("worker") ?? "game.js"), { type: "module" }),
    glue: at("origin-engine.js"),
    wasm: at("origin-engine_bg.wasm"),
    root: at("").replace(/\/$/, ""),
    basis: { js: at("basis/basis_transcoder.js"), wasm: at("basis/basis_transcoder.wasm") },
    autoplay: false,
    prime: false,
    // ?project=: checked startup data, as the export's config passes it.
    ...(params.has("project") ? { project: JSON.parse(params.get("project")!) } : {}),
    // ?tier=compat: the renderer made for its compatibility tier on any adapter (playtest-frames.ts --tier).
    ...(params.get("tier") === "compat" ? { renderTier: "compat" as const } : {}),
    dprCap: 1,
    onLog: (l) => lines.push(...l),
    onCrash: (m) => lines.push(`crash: ${m}`),
  });
  (globalThis as Record<string, unknown>)["__og_shell__"] = shell;
} catch (e) {
  (globalThis as Record<string, unknown>)["__og_shell_error__"] = e instanceof Error ? `${e.message}\n${e.stack}` : String(e);
}
