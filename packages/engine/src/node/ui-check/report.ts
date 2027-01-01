import { RULES, type UiCell, type UiFinding, type UiMeasure } from "./schema.ts";

export function cellName(c: UiCell): string {
  return [c.screen, c.state || null, c.breakpoint, c.locale || "game locale", c.style || null, c.layout || null, c.scale !== 100 ? `${c.scale} %` : null, c.highContrast ? "high contrast" : null].filter(Boolean).join(" ");
}

/** The same finding in several cells, once: by rule, paths and prop. */
export function mergeFindings(all: readonly UiFinding[]): UiFinding[] {
  const by = new Map<string, UiFinding>();
  for (const f of all) {
    const k = `${f.rule}\u0000${f.paths.join("\u0000")}`;
    const had = by.get(k);
    if (had) {
      for (const c of f.cells) if (!had.cells.includes(c)) had.cells.push(c);
      for (const a of f.at ?? []) if (!had.at!.some((h) => h.cell === a.cell)) had.at!.push(a);
    } else by.set(k, { ...f, cells: [...f.cells], at: [...(f.at ?? [])] });
  }
  return [...by.values()];
}

/** Measures whose low values are the ones read first (the rest, high first). */
const LOW_FIRST = new Set(["contrast", "text-size", "touch-target", "text-scale"]);

/**
 * Each measure's `n` values from one end, one per path (its lowest, or for
 * primary-actions and elements its highest, over the cells): what a reader
 * looks at first. The order is the only thing it adds; nothing is held to a bar.
 */
export function measureExtremes(measures: readonly UiMeasure[], n = 5): Map<string, UiMeasure[]> {
  const out = new Map<string, UiMeasure[]>();
  for (const id of new Set(measures.map((m) => m.measure))) {
    const low = LOW_FIRST.has(id);
    const by = new Map<string, UiMeasure>();
    for (const m of measures) {
      if (m.measure !== id) continue;
      const k = m.paths.join("\u0000");
      const had = by.get(k);
      if (!had || (low ? m.value < had.value : m.value > had.value)) by.set(k, m);
    }
    out.set(id, [...by.values()].sort((a, b) => (low ? a.value - b.value : b.value - a.value)).slice(0, n));
  }
  return out;
}

/** The parts drawn with the engine's plain look, the game's skin having none of their name: how many, then each screen's. */
export function plainText(plain: Readonly<Record<string, readonly string[]>>): string {
  const all = new Set(Object.values(plain).flat());
  if (all.size === 0) return "every part of the interface shown has a look of the game's own";
  const shown = Object.entries(plain).filter(([, parts]) => parts.length > 0);
  return [`${all.size} part(s) of the interface shown have the engine's plain look, the game's skin having none of their name (\`og api show Skin\`):`, ...shown.map(([screen, parts]) => `  ${screen}: ${parts.join(", ")}`)].join("\n");
}

/** The actions no control on the screen gives a phone's player, by screen; empty when no phone was inspected. */
export function touchText(without: Readonly<Record<string, readonly string[]>>): string {
  if (Object.keys(without).length === 0) return "";
  const shown = Object.entries(without).filter(([, actions]) => actions.length > 0);
  if (shown.length === 0) return "on a phone every live action with a key has a control on the screen";
  return ["on a phone these live actions have a key and no control on the screen (the `touch` of `Hud`; a press on the world that does the same is not seen here):", ...shown.map(([screen, actions]) => `  ${screen}: ${actions.join(", ")}`)].join("\n");
}

/** The screens shown that the skin names no design of. */
export function designText(designs: Readonly<Record<string, string | null>>): string {
  const without = Object.entries(designs).filter(([, d]) => d === null).map(([screen]) => screen);
  if (without.length === 0) return "each screen's design is laid over it in compare-<screen>.png: look at both and change what differs";
  return `no design to compare with: ${without.join(", ")}. A screen drawn whole before it is written, and named in the skin's \`designs\`, is laid over what the game shows (\`og api show Skin\`)`;
}

/** The report as text: one block per finding, each measure's extremes, then the rules not checkable yet. */
export function formatText(findings: readonly UiFinding[], header = "", measures: readonly UiMeasure[] = []): string {
  const L: string[] = [];
  if (header) L.push(header, "");
  L.push(`${findings.length} finding(s), ${measures.length} measure(s)`, "");
  for (const f of findings) {
    L.push(`- ${f.rule}: ${f.paths.join(" × ")}`);
    L.push(`    found    ${f.measured}`);
    L.push(`    change   ${f.prop}`);
    L.push(`    how      ${f.fix}`);
    L.push(`    in       ${f.cells.slice(0, 6).join("; ")}${f.cells.length > 6 ? `; and ${f.cells.length - 6} more` : ""}`);
  }
  const extremes = measureExtremes(measures);
  if (extremes.size) {
    L.push("", "Measures (no bar; each one's values from one end, one per path; all of them in check.json):");
    for (const [id, ms] of extremes) {
      L.push(`  ${id} (${LOW_FIRST.has(id) ? "lowest" : "highest"} first):`);
      for (const m of ms) L.push(`    ${m.value} ${m.unit}  ${m.paths.join(" × ")}  ${m.detail}  (${m.cell})`);
    }
  }
  const later = RULES.filter((r) => r.status !== "checked");
  if (later.length) {
    L.push("", "Partial or not checkable yet:");
    for (const r of later) L.push(`  ${r.status === "partial" ? "~" : "-"} ${r.id} (${r.status}): ${r.note}`);
  }
  return L.join("\n") + "\n";
}
