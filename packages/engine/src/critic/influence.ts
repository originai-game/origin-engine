import type { Scenario } from "./experiment.ts";
import type { Span } from "./source.ts";

export type Influence = {
  file: string; line: number; kind: string; name: string;
  reads: string[]; writes: string[];
  literals: { name: string; offset: number; text: string }[];
};

/** Omit files to explore in a disposable project only. Numeric changes stay
 * within a fraction of the original magnitude (one step for small integers). */
export type Discovery = {
  files?: string[];
  fraction?: number;
  boundaries?: boolean;
  ranges?: { name: string; min: number; max: number; integer?: boolean }[];
};

/** Name-based dependencies are hypotheses, including when multiple systems
 * write the same component. Only paired interventions can show an effect. */
export function traceInfluence(nodes: Influence[], game: Scenario["gameplay"], issues: string[]) {
  const writers = new Map<string, Influence[]>();
  for (const node of nodes) for (const name of node.writes) {
    if (!writers.has(name)) writers.set(name, []);
    writers.get(name)!.push(node);
  }
  const targets = [game.goal.target, game.progress];
  if (game.risk && (issues.includes("risk") || issues.includes("recovery"))) targets.unshift(game.risk.target);
  const paths = new Map<string, string[]>();
  for (const target of targets) {
    paths.set(target, [target]);
    if (!writers.has(target)) paths.set(target.split(".").at(-1)!, [target]);
  }
  const routes = new Map<Influence, string[]>();
  for (const [key, path] of paths) {
    for (const node of writers.get(key) ?? []) {
      if (routes.has(node)) continue;
      routes.set(node, path);
      for (const input of node.reads) if (!paths.has(input)) paths.set(input, [...path, input]);
    }
  }
  return [...routes].map(([node, path]) => ({ ...node, path }));
}

export function discover(routes: ReturnType<typeof traceInfluence>, scope: Discovery, read: (file: string) => string) {
  const fraction = scope.fraction ?? 0.25;
  if (!Number.isFinite(fraction) || fraction <= 0 || fraction > 1) throw new Error("expected discovery fraction in (0, 1]");
  const sites = new Map<string, Span>();
  for (const { file, literals, kind } of routes) {
    if (kind === "facts" || (scope.files && !scope.files.includes(file))) continue;
    for (const { name, offset, text } of literals) {
      const site = { name, file, offset, before: text };
      if (read(file).slice(offset, offset + text.length) !== text) throw new Error("AST source mismatch");
      const key = `${file}:${offset}`;
      if (/^[<>]=?$/.test(text)) {
        if (scope.boundaries) sites.set(key, { ...site, alternatives: [text.length === 1 ? `${text}=` : text[0]] });
        continue;
      }
      const value = Number(text);
      if (!Number.isFinite(value)) continue;
      const range = scope.ranges?.find(r => r.name === name);
      if (scope.ranges && !range) continue;
      const integer = /^-?\d+$/.test(text);
      const radius = integer ? Math.max(1, Math.floor(Math.abs(value) * fraction)) : Math.abs(value) * fraction;
      const bounds = range ?? { min: value - radius, max: value + radius, integer };
      if (!range && (bounds.min >= bounds.max || ![bounds.min, bounds.max].every(integer ? Number.isSafeInteger : Number.isFinite))) continue;
      sites.set(key, { ...site, min: bounds.min, max: bounds.max, integer: bounds.integer ?? false });
    }
  }
  return [...sites.values()];
}
