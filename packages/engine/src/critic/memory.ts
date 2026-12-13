import { createHash } from "node:crypto";
import { appendFileSync, existsSync, lstatSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Edit } from "./source.ts";
import { mechanisms, type Competitor, type Evolution, type Motif } from "./evolution.ts";

export function digest(value: unknown) {
  return createHash("sha256").update(JSON.stringify(value)).digest("hex");
}

type Version = { parent: string; identity: string; mechanism: Motif["mechanism"]; rhythms: string[]; gains: Record<string, number> };

export function exposed(directory: string, game: string, seed: number) {
  return existsSync(join(directory, digest(game), `seed-${digest(seed)}`));
}

/** Follow only verified, applied ancestors of the exact source tree. Keep
 * seed reservations even when the final check crashes or rejects the winner. */
export function lineage({ directory, game }: NonNullable<Evolution["memory"]>, identity: string, seeds: number[], holdout: number[]) {
  const root = join(directory, digest(game));
  mkdirSync(root, { recursive: true });
  const versions: Version[] = [];
  const path = (id: string) => join(root, `${id}.json`);
  let current = identity;
  while (existsSync(path(current))) {
    if (!lstatSync(path(current)).isFile() || versions.some(v => v.identity === current)) throw new Error("invalid design lineage");
    const version: Version = JSON.parse(readFileSync(path(current), "utf8"));
    if (version.identity !== current || !/^[a-f0-9]{64}$/.test(version.parent) || !mechanisms.includes(version.mechanism) ||
        !Array.isArray(version.rhythms) || !version.rhythms.every(r => /^(act|repeat|rest)(,(act|repeat|rest))*$/.test(r)) ||
        !Object.values(version.gains).every(Number.isFinite)) throw new Error("invalid design version");
    versions.push(version);
    current = version.parent;
  }
  const reservation = (seed: number) => join(root, `seed-${digest(seed)}`);
  if (!seeds.length || !holdout.length || ![...seeds, ...holdout].every(Number.isSafeInteger) ||
      new Set([...seeds, ...holdout]).size !== seeds.length + holdout.length) throw new Error("expected independent seeds");
  if (holdout.some(seed => exposed(directory, game, seed))) throw new Error("previously exposed seed in holdout");
  for (const seed of seeds) {
    const path = reservation(seed);
    if (!existsSync(path)) writeFileSync(path, "training", { flag: "wx" });
    else if (!lstatSync(path).isFile() || readFileSync(path, "utf8") !== "training") throw new Error("previously opened holdout");
  }
  return { versions, reserve() {
    for (const seed of holdout) writeFileSync(reservation(seed), identity, { flag: "wx" });
  }, record(next: string, winner: {
    code?: { passed: boolean }; critic?: { passed: boolean; gains: Record<string, number> };
    prediction?: Pick<Motif, "mechanism">; playtests?: Pick<Motif, "rhythm">[];
  }) {
    if (!winner.code?.passed || !winner.critic?.passed || !winner.playtests || !winner.prediction || !/^[a-f0-9]{64}$/.test(next) ||
        next === current || versions.some(v => v.identity === next)) throw new Error("unverified or repeated version");
    const version: Version = { parent: identity, identity: next, mechanism: winner.prediction.mechanism,
      rhythms: [...new Set(winner.playtests.map(p => p.rhythm.join(",")).filter(Boolean))], gains: winner.critic.gains };
    writeFileSync(path(next), JSON.stringify(version), { flag: "wx" });
  } };
}

/** Transfer counts and a verified action rhythm, never names, text or keys. */
export function designerMemory({ directory, game }: NonNullable<Evolution["memory"]>, axis: Evolution["axis"]) {
  if (!game.trim()) throw new Error("expected a stable game identifier");
  mkdirSync(directory, { recursive: true });
  const path = join(directory, `designer-${axis}.jsonl`);
  const id = digest(game);
  const history = new Map<string, boolean>();
  const patterns = new Map<string, Motif>();
  if (existsSync(path)) {
    if (!lstatSync(path).isFile()) throw new Error("invalid designer memory");
    for (const line of readFileSync(path, "utf8").split("\n")) {
      if (!line) continue;
      const { game, mechanism, verified, rhythm } = JSON.parse(line);
      if (!/^[a-f0-9]{64}$/.test(game) || !mechanisms.includes(mechanism) || typeof verified !== "boolean") throw new Error("invalid design observation");
      if (game === id) continue;
      const key = `${mechanism}:${game}`;
      history.set(key, verified);
      patterns.delete(key);
      if (verified && rhythm !== undefined) {
        if (!Array.isArray(rhythm) || !rhythm.length || rhythm.length > 128 || rhythm.some(s => !["act", "repeat", "rest"].includes(s))) throw new Error("invalid rhythm");
        patterns.set(key, { mechanism, rhythm });
      }
    }
  }
  const lessons = mechanisms.flatMap(mechanism => {
    const games = [...history].filter(([key]) => key.startsWith(`${mechanism}:`));
    const verified = games.filter(([, passed]) => passed).length;
    return games.length ? [{ mechanism, verified, refuted: games.length - verified }] : [];
  });
  const motifs = [...new Map([...patterns.values()].map(m => [JSON.stringify(m), m])).values()];
  return { lessons, motifs, remember(trials: Competitor[], winner?: Competitor) {
    const records = new Map<string, boolean>();
    for (const trial of trials) if (trial.prediction && trial.critic && !trial.critic.passed) records.set(trial.prediction.mechanism, false);
    if (winner?.prediction) records.set(winner.prediction.mechanism, true);
    const rhythm = winner?.playtests?.[0]?.rhythm;
    if (records.size) appendFileSync(path, [...records].map(([mechanism, verified]) => JSON.stringify({ game: id, mechanism, verified,
      ...(verified && rhythm?.length && { rhythm }) }) + "\n").join(""));
  } };
}

// Transfer directions, never another game's source, paths, values or votes.
// A memory hit can reorder legal options but cannot add an edit or waive a gate.
function pattern({ name, before, after }: Edit) {
  const delta = Number(after) - Number(before);
  return digest([name, Number.isFinite(delta) ? Math.sign(delta) : [before, after]]);
}

export function repairMemory(directory: string, target: string, issues: string[]) {
  mkdirSync(directory, { recursive: true });
  const path = join(directory, `${digest([target, [...new Set(issues)].sort()])}.jsonl`);
  const records = new Map<string, Set<string>>();
  if (existsSync(path)) {
    if (!lstatSync(path).isFile()) throw new Error("invalid repair memory");
    for (const line of readFileSync(path, "utf8").split("\n")) {
      if (!line) continue;
      const { identity, patterns } = JSON.parse(line);
      if (typeof identity !== "string" || !Array.isArray(patterns) || !patterns.every(p => typeof p === "string")) throw new Error("invalid repair memory");
      records.set(identity, new Set(patterns));
    }
  }
  return {
    support(edits: Edit[]) {
      const keys = edits.map(pattern);
      let count = 0;
      for (const patterns of records.values()) if (keys.every(key => patterns.has(key))) count++;
      return count;
    },
    remember(identity: string, edits: Edit[]) {
      const patterns = edits.map(pattern);
      if (records.has(identity) && patterns.every(key => records.get(identity)!.has(key))) return;
      appendFileSync(path, JSON.stringify({ identity, patterns }) + "\n");
    },
  };
}
