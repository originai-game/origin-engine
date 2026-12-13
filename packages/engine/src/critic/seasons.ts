import { existsSync, mkdirSync, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import type { Database } from "bun:sqlite";
import { runDesigner, type DesignStudy, type Session } from "../critic.ts";
import { workspace, type Edit } from "./source.ts";
import { digest, exposed } from "./memory.ts";
import type { Evolution } from "./evolution.ts";
import type { KeyStep } from "./experiment.ts";
import type { CareerProfile } from "./psychology.ts";
import type { Goals } from "./playtest.ts";
import type { LiveComparison } from "./live.ts";
import type { compareLab } from "./lab.ts";

export type Season = Omit<DesignStudy, "holdout" | "evolution" | "rejected" | "explored"> & {
  /** Stable experiment identifier. Change it when changing host callbacks. */
  season: string;
  evolution: Evolution & { memory: NonNullable<Evolution["memory"]> };
  /** One fresh block per generation. The number of blocks bounds total work. */
  holdouts: number[][];
  patience: number;
};

type Epoch = {
  parent: string; identity: string; reason: string; edits: Edit[]; gains: Record<string, number>;
  winners: KeyStep[][]; proposals: number;
  explored?: (keyof Goals)[];
  lab?: ReturnType<typeof compareLab>;
  phenotype?: { rhythms: string[]; openings: number; quality: number };
  learning?: { player: string; seed: number; quit: boolean; winRate: number; brier: number }[];
  rejected?: NonNullable<DesignStudy["rejected"]>;
  /** Matched training careers for a later blind panel. Never export holdout sessions. */
  comparisons?: { baseline: CareerProfile; candidate: CareerProfile }[];
};

/** The host serves immutable builds by source identity. Only compare adjacent
 * builds: the measured gains and matched careers belong to that exact pair. */
export function seasonComparison(game: string, epoch: Epoch, player: string, seed: number): LiveComparison {
  const profiles = epoch.comparisons?.find(p => p.baseline.player === player && p.baseline.seed === seed);
  if (!profiles || !epoch.edits.length || epoch.parent === epoch.identity) throw new Error("missing verified career pair");
  return structuredClone({ pair: { game, baseline: epoch.parent, candidate: epoch.identity, gains: epoch.gains }, ...profiles });
}

/** Rank absolute quality on the common training block, never on different
 * holdouts. The journal prefix ending at epoch reconstructs each elite. */
export function diversity(epochs: Epoch[]) {
  const cells = new Map<string, { epoch: number; identity: string } & NonNullable<Epoch["phenotype"]>>();
  for (const [epoch, { identity, phenotype, edits }] of epochs.entries()) {
    if (!phenotype || !edits.length) continue;
    const key = JSON.stringify([phenotype.rhythms, phenotype.openings]);
    const prior = cells.get(key);
    if (!prior || prior.quality < phenotype.quality) cells.set(key, { epoch, identity, ...phenotype });
  }
  return [...cells.values()];
}

/** Preview a verified variant against the season's original tree without writing it back. */
export function previewElite(project: string, epochs: Epoch[], identity: string) {
  const elite = diversity(epochs).find(e => e.identity === identity);
  if (!elite) throw new Error("unknown elite");
  const work = workspace(project);
  try {
    if (epochs[0].parent !== work.identity) throw new Error("expected season origin");
    const edits = epochs.slice(0, elite.epoch + 1).flatMap(e => e.edits);
    const files = [...new Set(edits.map(e => e.file))];
    for (const file of files) work.read(file, !existsSync(join(project, file)));
    work.reset(edits);
    if (work.stagedIdentity() !== identity) throw new Error("elite checkpoint mismatch");
    return files.map(file => ({ file, source: readFileSync(join(work.stage, file), "utf8") }));
  } finally { work.close(); }
}

function seasonContract(plan: Season, limit: number) {
  const { season, holdouts, patience, apply, reviewer, generate, isolation, ...study } = plan;
  const { directory, game } = study.evolution.memory;
  const seeds = [...study.seeds, ...holdouts.flat()];
  if (!season.trim() || !game.trim() || !study.seeds.length || !holdouts.length || holdouts.length > 256 ||
      ![limit, patience].every(x => Number.isSafeInteger(x) && x > 0) || study.modules.some(m => m.create && m.region !== undefined) ||
      holdouts.some(h => !h.length || (study.journey || study.evolution.campaign) && h.length !== study.seeds.length) ||
      seeds.some(x => !Number.isInteger(x) || x < 0 || x > 0xffffffff) || new Set(seeds).size !== seeds.length) {
    throw new Error("invalid season budget, scope or independent seed blocks");
  }
  return { study, contract: digest([study, holdouts, patience, String(study.accept), String(study.visuals)]),
    path: join(directory, `season-${digest([game, season])}.sqlite`) };
}

function journal(db: Database, contract: string) {
  const [header, ...epochs] = db.query("SELECT body FROM journal ORDER BY id").all().map(row => JSON.parse(String(row.body))) as
    [{ contract: string; origin: string }, ...Epoch[]];
  if (header?.contract !== contract) throw new Error("season contract changed");
  return { origin: header.origin, epochs };
}

function advanceScope(modules: Season["modules"], strategies: Map<string, KeyStep[]>, epoch: Epoch) {
  for (const edit of epoch.edits) {
    const mod = modules.find(m => m.file === edit.file);
    if (!mod || mod.region !== undefined && mod.region !== edit.before) throw new Error("changed season scope");
    if (mod.region !== undefined) mod.region = edit.after;
    delete mod.create;
  }
  for (const input of epoch.winners) strategies.set(digest(input), input);
}

export type EvolutionBranch = Pick<Season, "seeds" | "holdouts" | "reviewer"> & {
  elite: string; session: Session; objective?: string;
};

/** Fork the recorded archive, not caller-supplied edits. Resume by repeating
 * the parent season and elite. The limit applies separately to each branch. */
export async function runBranches(project: string, plan: Season, branches: EvolutionBranch[], limit?: number) {
  const parent = seasonContract(plan, plan.holdouts.length);
  const { directory, game } = plan.evolution.memory;
  const { Database } = await import("bun:sqlite");
  function readArchive({ path, contract }: ReturnType<typeof seasonContract>) {
    const db = new Database(path, { readonly: true });
    try { return journal(db, contract); } finally { db.close(); }
  }
  const archive = readArchive(parent);
  const elites = diversity(archive.epochs);
  const seeds = new Set([...plan.seeds, ...plan.holdouts.flat()]);
  const sessions = new Set([plan.reviewer]);
  if (!branches.length || new Set(branches.map(b => b.elite)).size !== branches.length) throw new Error("expected distinct elites");
  const forks = branches.map(({ elite, session, reviewer, seeds: training, holdouts, objective = plan.objective }) => {
    const cell = elites.find(e => e.identity === elite);
    if (!cell) throw new Error("unknown elite");
    for (const s of [session, reviewer]) {
      if (!s || sessions.has(s)) throw new Error("expected independent branch sessions");
      sessions.add(s);
    }
    const modules = structuredClone(plan.modules), strategies = new Map<string, KeyStep[]>();
    const prefix = archive.epochs.slice(0, cell.epoch + 1);
    let head = archive.origin;
    for (const epoch of prefix) {
      if (epoch.parent !== head) throw new Error("broken season ancestry");
      advanceScope(modules, strategies, epoch);
      head = epoch.identity;
    }
    const defend = [...plan.defend ?? [], ...Array.from(strategies.values(), (inputs, n) => ({ name: `ancestor${n}`, inputs }))];
    const season = `branch-${digest([plan.season, elite])}`;
    const child = { ...plan, season, objective, modules, defend, reviewer, seeds: training, holdouts, apply: false };
    const contract = seasonContract(child, limit ?? holdouts.length);
    const resume = existsSync(contract.path);
    if (resume && readArchive(contract).origin !== elite) throw new Error("branch origin changed");
    for (const seed of [...training, ...holdouts.flat()]) {
      if (seeds.has(seed) || !resume && exposed(directory, game, seed)) throw new Error("expected fresh independent branch seeds");
      seeds.add(seed);
    }
    return { elite, session, child, prefix };
  });
  const results = await Promise.allSettled(forks.map(async ({ elite, session, child, prefix }) => {
    const work = workspace(project);
    try {
      if (archive.origin !== work.identity) throw new Error("expected season origin");
      for (const mod of plan.modules) if (mod.create) work.read(mod.file, true);
      work.reset(prefix.flatMap(e => e.edits));
      if (work.stagedIdentity() !== elite) throw new Error("elite checkpoint mismatch");
      const result = await runEvolution(work.stage, session, child, limit);
      return { elite, season: child.season, ...result };
    } finally { work.close(); }
  }));
  return results.map(result => {
    if (result.status === "rejected") throw result.reason;
    return result.value;
  });
}

/** Run on a private lineage. A pause never publishes a partial generation.
 * SQLite owns the writer lease; after a crash an opened holdout stays spent
 * even if the corresponding generation never reached the journal. */
export async function runEvolution(project: string, session: Session, plan: Season, limit = plan.holdouts.length) {
  const { study, contract, path } = seasonContract(plan, limit);
  const { holdouts, patience, apply, reviewer, generate, isolation } = plan;
  const { directory, game } = study.evolution.memory;
  mkdirSync(directory, { recursive: true });
  const root = realpathSync(project);
  if (realpathSync(directory) === root || realpathSync(directory).startsWith(root + "/")) throw new Error("keep evolution memory outside project");
  const { Database } = await import("bun:sqlite");
  const db = new Database(path);
  try {
    db.exec("CREATE TABLE IF NOT EXISTS journal (id INTEGER PRIMARY KEY, body TEXT NOT NULL); BEGIN IMMEDIATE");
    const append = (row: unknown) => db.query("INSERT INTO journal(body) VALUES (?)").run(JSON.stringify(row));
    const work = workspace(root);
    try {
      if (!db.query("SELECT 1 FROM journal LIMIT 1").get()) {
        if (holdouts.flat().some(seed => exposed(directory, game, seed))) throw new Error("previously exposed season holdout");
        append({ contract, origin: work.identity });
        db.exec("COMMIT; BEGIN IMMEDIATE");
      }
      const { origin, epochs } = journal(db, contract);
      const edits: Edit[] = [];
      const modules = structuredClone(study.modules);
      const strategies = new Map<string, KeyStep[]>();
      let head = origin, misses = 0;
      function advance(epoch: Epoch) {
        if (epoch.parent !== head) throw new Error("broken season ancestry");
        advanceScope(modules, strategies, epoch);
        edits.push(...epoch.edits);
        head = epoch.identity;
        misses = epoch.edits.length ? 0 : misses + 1;
      }
      for (const epoch of epochs) advance(epoch);
      const stopped = () => misses >= patience ? "plateau" : epochs.length === holdouts.length ? "budget" : "paused";
      if (work.identity !== origin) {
        if (work.identity !== head || stopped() === "paused") throw new Error("season project changed");
        return { epochs, elites: diversity(epochs), head, reason: stopped(), applied: true };
      }
      for (const mod of study.modules) if (mod.create) work.read(mod.file, true);
      work.reset(edits);
      if (work.stagedIdentity() !== head) throw new Error("season checkpoint mismatch");
      for (let i = 0; i < limit && stopped() === "paused"; i++) {
        const holdout = holdouts[epochs.length];
        const epoch: Epoch = { parent: head, identity: head, reason: "spent holdout", edits: [], gains: {}, winners: [], proposals: 0 };
        if (!holdout.some(seed => exposed(directory, game, seed))) {
          const defend = [...study.defend ?? [], ...Array.from(strategies.values(), (inputs, n) => ({ name: `winner${n}`, inputs }))];
          const rejected = epochs.flatMap(e => e.parent === head ? e.rejected ?? [] : []);
          const explored = epochs.flatMap(e => e.explored ?? []);
          const result = await runDesigner(work.stage, session, { ...study, generate, reviewer, isolation, modules, holdout, defend, rejected, explored, apply: true });
          if (result.memoryError) throw new Error(result.memoryError);
          epoch.reason = result.reason;
          epoch.proposals = result.trials.length;
          epoch.explored = result.trials.flatMap(t => t.discovery?.goal ? [t.discovery.goal.key] : []);
          if (!result.applied) {
            epoch.rejected = result.trials.flatMap(t => t.hypothesis && t.edits.length ? [{
              fingerprint: digest(t.edits), hypothesis: t.hypothesis, gains: t.critic?.gains ?? {},
              failedPolicies: [...new Set(t.evidence.filter(p => !p.passed).map(p => p.player))],
            }] : []);
          } else if (result.accepted) {
            const best = result.trials[result.evolution!.ranking[0].index];
            epoch.identity = work.stagedIdentity();
            epoch.edits = result.accepted;
            epoch.gains = best.critic!.gains;
            epoch.winners = best.playtests!.map(p => p.winner.inputs);
            if (best.studio?.lab) epoch.lab = best.studio.lab;
            epoch.phenotype = { rhythms: [...new Set(best.playtests!.map(p => p.rhythm.join(",")))].sort(),
              openings: Math.min(...best.playtests!.map(p => p.metrics.variety)),
              quality: Math.min(...best.playtests!.map(p => p.metrics[study.evolution.axis])) };
            if (best.studio?.learning) epoch.learning = best.studio.learning.players.map(({ player, seed, quit, winRate, brier }) =>
              ({ player, seed, quit, winRate, brier }));
            if (study.evolution.career) {
              const profile = ({ player, seed, protocol, history }: CareerProfile) => ({ player, seed, protocol, history });
              epoch.comparisons = result.evolution!.original.map((p, i) => ({ baseline: profile(p), candidate: profile(best.playtests![i]) }));
            }
          }
        }
        advance(epoch);
        epochs.push(epoch);
        append(epoch);
        db.exec("COMMIT; BEGIN IMMEDIATE");
        if (db.query("SELECT COUNT(*) AS n FROM journal").get()?.n !== epochs.length + 1) throw new Error("season advanced concurrently");
      }
      const publish = apply === true && stopped() !== "paused" && edits.length > 0;
      work.finish(edits, publish);
      return { epochs, elites: diversity(epochs), head, reason: stopped(), applied: publish };
    } finally { work.close(); }
  } finally { db.close(); }
}
