// Build-time brand for the player shell: the mark
// `og build` inlines into index.html, derived from the default brand assets
// in `shell/brand/` (overridable via `brandDir` for custom host platforms).
// Nothing here is drawn: every path comes from origin-mark.svg.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const BRAND_DIR = join(dirname(fileURLToPath(import.meta.url)), "brand");

function brandFile(name: string, brandDir = BRAND_DIR): string {
  return readFileSync(join(brandDir, name), "utf8");
}

interface Parts {
  viewBox: string;
  outer: { transform: string; paths: string };
  inner: { transform: string; paths: string };
  hub: string;
}

function parts(svg: string): Parts {
  const arm = (name: string) => {
    const m = new RegExp(`<g data-part="${name}"><g transform="([^"]+)">([\\s\\S]*?)</g></g>`).exec(svg);
    if (!m) throw new Error(`origin-mark.svg lacks the ${name} arms`);
    return { transform: m[1]!, paths: m[2]! };
  };
  const hub = /<g data-part="hub">([\s\S]*?)<\/g>/.exec(svg)?.[1];
  const viewBox = /viewBox="([^"]+)"/.exec(svg)?.[1];
  if (!hub || !viewBox) throw new Error("origin-mark.svg lacks the hub or the viewBox");
  return { viewBox, outer: arm("outer"), inner: arm("inner"), hub };
}

/** The `engine` product mark (the symbol's inner arms and core ring), still, for "Made with Origin Engine". */
export function engineMark(svg = brandFile("origin-mark.svg")): string {
  const p = parts(svg);
  return `<svg class="og-engine-mark" viewBox="${p.viewBox}" fill="currentColor" aria-hidden="true" focusable="false">`
    + `<g transform="${p.inner.transform}">${p.inner.paths}</g>${p.hub}</svg>`;
}

/** The shell's token values (brand/tokens.css). */
export function shellTokens(): string {
  return brandFile("tokens.css").replace(/\/\*[\s\S]*?\*\//g, "").trim();
}
