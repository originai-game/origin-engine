import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ENGINE_ROOT } from "./build.ts";
import { ENGINE_VERSION, type GameProfile, type ProjectSettings, type PublishSettings } from "./web-build-settings.ts";
import { engineMark, shellTokens } from "../../shell/brand.ts";

export const SHELL_DIR = join(ENGINE_ROOT, "shell");
/**
 * The Player transports the shell speaks: `frame` (protocol 2 over postMessage to a
 * framing Player) and `page` (protocol 2 over same-origin HTTP when the page is the
 * top-level document). Written as `<meta name="og-player">` and og-build.json `player`.
 */
export const PLAYER_TRANSPORTS = ["frame", "page"] as const;
/** A PNG's width and height (its IHDR), or null when the bytes are not a PNG. */
export function pngSize(bytes: Uint8Array): { width: number; height: number } | null {
  const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (bytes.length < 24 || sig.some((b, i) => bytes[i] !== b)) return null;
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return { width: v.getUint32(16), height: v.getUint32(20) };
}

/** `"16:9"` as a ratio, or null. */
export function aspectRatio(aspect: string | null): number | null {
  const m = aspect ? /^(\d+(?:\.\d+)?):(\d+(?:\.\d+)?)$/.exec(aspect) : null;
  if (!m) return null;
  const r = Number(m[1]) / Number(m[2]);
  return Number.isFinite(r) && r > 0 ? r : null;
}

const escapeHtml = (s: string) => s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

/** The ground of a game that names none (crates/og-runtime/src/present/loading.rs). */
const GROUND = "#14161b";

/** What shows before the game can draw its loading screen: project.ts `publish.loading`. */
export const loadingGround = (p: PublishSettings): string => (typeof p.loading === "object" && p.loading?.color) || GROUND;

/** Black or white, whichever reads on `ground`: the loading component's own rule (src/ui/loading.ts). */
function ink(ground: string): string {
  const n = Number.parseInt(ground.slice(1), 16);
  return (0.2126 * (n >> 16) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255)) / 255 > 0.55 ? "#000" : "#fff";
}

/** shell.css as a build writes it: the tokens, the loading ground and its rules. */
export function shellCss(ground = GROUND): string {
  return [shellTokens(), `:root{--og-ground:${ground};--og-on-ground:${ink(ground)}}`, readFileSync(join(SHELL_DIR, "shell.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "").replace(/\n\s*/g, "\n").trim()].join("\n") + "\n";
}

/**
 * install.js: keeps Chromium's beforeinstallprompt, which fires before the shell's module has
 * booted (shell/page.ts installPwa offers it). A classic script in the head, so it runs first.
 */
export const INSTALL_SCRIPT = 'addEventListener("beforeinstallprompt",function(e){e.preventDefault();window.__ogInstallPrompt=e});\n';

/**
 * index.html: the shell's markup with its marks and configuration inlined, and no inline
 * script or style, so a Content-Security-Policy of `script-src 'self'` and `style-src 'self'`
 * serves it: its CSS is `css` (shell.css) and, with a manifest,
 * `install` (install.js) runs in the head. `play`, `css` and `install` are the served names.
 */
export function pageHtml(o: { settings: ProjectSettings; profile: GameProfile; publish: boolean; config: Record<string, unknown>; icon: string; pwa: boolean; loadingImage?: string; play?: string; css?: string; install?: string }): string {
  const play = o.play ?? "play.js";
  // `<` cannot appear in the JSON's strings unescaped, so the script element cannot be closed early.
  const config = JSON.stringify(o.config).replace(/</g, "\\u003c");
  const title = escapeHtml(o.settings.name);
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content">
<meta name="og-engine" content="${escapeHtml(ENGINE_VERSION)}">
<meta name="og-build" content="${o.publish ? "publish" : "dev"}">
<meta name="og-profile" content="${o.profile}">
<meta name="og-player" content="${PLAYER_TRANSPORTS.join(" ")}">
<meta name="theme-color" content="${loadingGround(o.settings.publish)}">
<meta name="color-scheme" content="dark">
<meta name="mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
<meta name="apple-mobile-web-app-title" content="${escapeHtml(o.settings.publish.shortName ?? o.settings.name)}">
<title>${title}</title>
<link rel="icon" href="./${o.icon}">
<link rel="apple-touch-icon" href="./${o.icon}">
${o.pwa ? `<link rel="manifest" href="./manifest.webmanifest">\n<script src="./${o.install ?? "install.js"}"></script>\n` : ""}<link rel="stylesheet" href="./${o.css ?? "shell.css"}">
${o.loadingImage ? `<link rel="preload" as="image" fetchpriority="high" href="./${o.loadingImage}">\n` : ""}<link rel="modulepreload" href="./${play}">
</head>
<body>
<div id="og-stage"><canvas id="og-canvas" tabindex="0" aria-label="${title}"></canvas></div>
<div id="og-boot" class="og-layer" role="progressbar" aria-label="Loading" aria-valuemin="0" aria-valuemax="100">
${o.loadingImage ? `<img class="og-boot-image" src="./${o.loadingImage}" alt="" decoding="sync">\n` : ""}<div class="og-boot-line"><i></i></div>
</div>
<div id="og-gate" class="og-layer" hidden><button type="button" aria-label="Click to start"></button></div>
<div id="og-error" class="og-layer" role="alert" hidden>
<div class="og-card">
<h1></h1>
<p></p>
<details><summary>Log</summary><pre id="og-error-log"></pre></details>
<details hidden><summary>World</summary><pre id="og-error-dump"></pre></details>
<div class="og-actions"><button type="button" data-action="reload">Reload</button><button type="button" data-action="copy">Copy report</button></div>
</div>
</div>
<div id="og-install" role="dialog" aria-label="Install" hidden><span></span><button type="button"></button><button type="button"></button></div>
<button id="og-back" type="button" aria-label="Back" hidden><svg viewBox="0 0 24 24" aria-hidden="true"><path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="m15 6-6 6 6 6"/></svg><span>Back</span></button>
<a id="og-made-with" href="https://origingame.ai" target="_blank" rel="noopener"${o.settings.publish.madeWith ? "" : " hidden"}>${engineMark()}<span>Made with Origin Engine</span></a>
<script type="application/json" id="og-config">${config}</script>
<script type="module" src="./${play}"></script>
</body>
</html>
`;
}

/**
 * The `_headers` file: COOP/COEP when the project wants isolation, CORP and
 * caching always; each content-hashed file (`hashed`, its served paths) is
 * cached for a year, immutable: its name changes with its bytes.
 */
export function headersFile(isolation: PublishSettings["isolation"], hashed: readonly string[] = []): string {
  const lines = ["/*", "  Cross-Origin-Resource-Policy: cross-origin", "  X-Content-Type-Options: nosniff"];
  if (isolation !== "off") lines.push("  Cross-Origin-Opener-Policy: same-origin", "  Cross-Origin-Embedder-Policy: require-corp");
  lines.push(
    "/index.html",
    "  Cache-Control: no-cache",
    "/",
    "  Cache-Control: no-cache",
    "/sw.js",
    "  Cache-Control: no-cache",
    "/og-build.json",
    "  Cache-Control: no-cache",
    "/*.wasm",
    "  Content-Type: application/wasm",
    "/manifest.webmanifest",
    "  Content-Type: application/manifest+json",
  );
  for (const f of hashed) lines.push(`/${f}`, "  Cache-Control: public, max-age=31536000, immutable");
  return lines.join("\n") + "\n";
}
