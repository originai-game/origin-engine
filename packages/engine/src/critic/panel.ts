import { createHmac } from "node:crypto";
import type { Evolution } from "./evolution.ts";
import { comparisonReport, type LiveComparison, type LiveSession } from "./live.ts";
import { assignPreference, fitPreferences, preference, readPreference, type PreferencePair, type PreferenceResponse } from "./preferences.ts";
import { fitQuits, fitReplay, fitReturns, psychology, type QuitSample, type ReplaySample, type ReturnSample } from "./psychology.ts";

type Panel = {
  file: string; secret: string; source: "human" | "synthetic";
  validationGames: string[]; windowMs: number; minimumPlayers: number;
};
type Assignment = Omit<ReplaySample, "response">;
type Play = { token: string; session: string; started: number; ended: number; outcome: "completed" | "quit" };
type Entry = Assignment & {
  plays: Play[]; response?: PreferenceResponse;
  pending?: Pick<Play, "token" | "session" | "started">;
  sealed?: number | "lost";
};
type Plan = { comparisons: LiveComparison[]; playersPerGame: number };
export type LivePanel<Auth> = Panel & Plan & {
  /** Check the host's authenticated context and current study consent on every call. */
  authorize: (auth: Auth) => { player: string; consent: boolean } | null;
};

function validId(value: string) { return typeof value === "string" && !!value && value.trim() === value; }
function validTime(value: number) { return Number.isSafeInteger(value) && value >= 0; }

function freeze(value: unknown) {
  if (!value || typeof value !== "object" || Object.isFrozen(value)) return;
  Object.freeze(value);
  for (const child of Object.values(value)) freeze(child);
}

/** Trusted host only: authenticate the participant before calling, record
 * sessions from the game host, and send only the opaque ballot to the client.
 * Diagnostic only; only openLivePanel can release models. */
export async function openPanel(config: Panel) {
  const { panel } = await connect(config);
  return { ...panel, report: (watermark: number) => panel.report(watermark) };
}

/** Server only. Give clients just enroll's blind ballot. Resolve the immutable
 * build on the host; start before play, finish from the host lifecycle, never
 * from game telemetry. Use a fresh file and high-entropy secret per study. */
export async function openLivePanel<Auth>(config: LivePanel<Auth>) {
  const { authorize, playersPerGame, windowMs, minimumPlayers } = config;
  const comparisons = structuredClone(config.comparisons);
  const games = new Map(comparisons.map(c => [c.pair.game, c]));
  if (typeof authorize !== "function" || !games.size || games.size !== comparisons.length ||
      !Number.isSafeInteger(playersPerGame) || playersPerGame < minimumPlayers) throw new Error("invalid live plan");
  for (const { pair, baseline, candidate } of comparisons) {
    assignPreference({ ...pair, player: "validation" }, config.secret);
    validateCareers(baseline, candidate);
  }
  const { panel, db, key, transaction, update, enroll, record, sessionKey } = await connect(config, { comparisons, playersPerGame });
  function identity(auth: Auth, consent = true) {
    const grant = authorize(auth);
    if (!grant || !validId(grant.player)) throw new Error("live authorization required");
    if (consent && grant.consent !== true) throw new Error("participant consent required");
    return grant.player;
  }
  function binding(player: string, event: LiveSession) {
    const { id, token, session, started, build } = event;
    if (![id, token, session, build].every(validId) || !validTime(started) || panel.resolve(player, id, token) !== build) {
      throw new Error("invalid live session binding");
    }
    return { token, session: sessionKey(session), started };
  }
  function report(watermark: number) {
    const groups = comparisonReport(comparisons, playersPerGame, minimumPlayers);
    const snapshot = transaction(() => panel.report(watermark, groups));
    return { ...snapshot, comparisons: groups.results(), automaticPublish: false as const };
  }
  return {
    enroll(auth: Auth, game: string) {
      const player = identity(auth), comparison = games.get(game);
      if (!comparison) throw new Error("unknown live comparison");
      return transaction(() => {
        if (db.query("SELECT 1 FROM withdrawn WHERE participant=?").get(key(player))) throw new Error("withdrawn");
        return enroll({ ...comparison, pair: { ...comparison.pair, player } }, true);
      });
    },
    resolve(auth: Auth, id: string, token: string) { return panel.resolve(identity(auth), id, token); },
    start(auth: Auth, event: LiveSession) {
      const player = identity(auth);
      update(player, event.id, entry => {
        const next = binding(player, event);
        const prior = [entry.pending, ...entry.plays].find(p => p?.session === next.session);
        if (prior && prior.token === next.token && prior.started === next.started) return;
        if (prior || entry.pending || entry.sealed !== undefined || next.started < (entry.plays.at(-1)?.ended ?? 0)) {
          throw new Error("duplicate, overlapping or sealed session");
        }
        if (!db.query("INSERT OR IGNORE INTO sessions VALUES (?)").run(next.session).changes) throw new Error("duplicate session");
        entry.pending = next;
      });
    },
    finish(auth: Auth, event: LiveSession & Pick<Play, "ended" | "outcome">) {
      const player = identity(auth);
      update(player, event.id, entry => {
        const next = binding(player, event);
        const prior = entry.plays.find(p => p.session === next.session);
        if (!prior && (entry.sealed !== undefined || !entry.pending || key(entry.pending) !== key(next))) throw new Error("unmatched live start");
        record(entry, event);
        if (!prior) delete entry.pending;
      });
    },
    respond(auth: Auth, response: Omit<PreferenceResponse, "player" | "quitReasons">) {
      const { id, choice, replay } = response;
      panel.respond(identity(auth), { id, choice, replay });
    },
    /** Attest complete host coverage through this timestamp, or explicitly
     * censor the entire ballot on any gap. Elapsed time alone is not evidence. */
    seal(auth: Auth, id: string, through: number | "lost") {
      update(identity(auth), id, entry => {
        if (entry.sealed !== undefined && entry.sealed !== through) throw new Error("already sealed");
        if (through !== "lost") {
          const first = entry.plays[0], second = entry.plays.find(p => p.token !== first.token);
          if (!validTime(through) || entry.pending || !second || through < second.ended + windowMs || through < entry.plays.at(-1)!.ended) {
            throw new Error("incomplete live follow-up");
          }
        }
        entry.sealed = through;
      });
    },
    withdraw(auth: Auth) {
      const player = identity(auth, false);
      return transaction(() => {
        db.query("INSERT OR IGNORE INTO withdrawn VALUES (?)").run(key(player));
        return panel.withdraw(player);
      });
    },
    report,
    /** Read a fresh snapshot rather than trusting caller-supplied models or a
     * stale report after withdrawal. Replace learned signals, not author gates. */
    freezeEvolution<E extends Evolution>(watermark: number, evolution: E):
      Omit<E, "preferences" | "psychology"> & Pick<Evolution, "preferences" | "psychology"> {
      const { source, signals } = report(watermark);
      if (source !== "human" || (!signals.preferences && !signals.psychology)) throw new Error("expected validated signals from a complete human cohort");
      const { preferences, psychology: prior, ...author } = structuredClone(evolution);
      const { replay, quit, ...bounds } = prior ?? {};
      const next = { ...author, ...signals, ...((prior || signals.psychology) && { psychology: { ...bounds, ...signals.psychology } }) };
      if (next.psychology) {
        if (!next.career) throw new Error("psychology requires a career");
        psychology([comparisons[0].baseline], next.psychology);
      }
      if (next.preferences) preference(next.preferences, comparisons[0].pair.gains);
      freeze(next);
      return next;
    },
    close: panel.close,
  };
}

function validateCareers(baseline: Assignment["baseline"], candidate: Assignment["candidate"]) {
  if (baseline.seed !== candidate.seed || baseline.player !== candidate.player || baseline.protocol !== candidate.protocol) {
    throw new Error("unpaired panel careers");
  }
  psychology([baseline, candidate], {});
}

async function connect(config: Panel, plan?: Plan) {
  const { file, secret, source, validationGames, windowMs, minimumPlayers } = config;
  const validation = new Set(validationGames);
  if (!file || !secret.trim() || !["human", "synthetic"].includes(source) || !validation.size ||
      ![windowMs, minimumPlayers].every(n => Number.isSafeInteger(n) && n > 0)) throw new Error("invalid panel contract");
  const key = (value: unknown) => createHmac("sha256", secret).update(JSON.stringify(value)).digest("hex");
  const sessionKey = (session: string) => key(plan ? ["session", session] : session);
  const contract = key([source, [...validation].sort(), windowMs, minimumPlayers, ...(plan ? [plan] : [])]);
  const { Database } = await import("bun:sqlite");
  const db = new Database(file);
  db.exec(`CREATE TABLE IF NOT EXISTS panel (id INTEGER PRIMARY KEY, contract TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS ballots (id TEXT PRIMARY KEY, participant TEXT NOT NULL, split INTEGER NOT NULL,
      comparison TEXT NOT NULL UNIQUE, features TEXT NOT NULL, body TEXT NOT NULL);
    CREATE INDEX IF NOT EXISTS by_player ON ballots(participant, split)`);
  db.query("INSERT OR IGNORE INTO panel VALUES (1,?)").run(contract);
  if (db.query("SELECT contract FROM panel WHERE id=1").get()?.contract !== contract) {
    db.close();
    throw new Error("panel contract changed");
  }
  if (plan) db.exec(`CREATE TABLE IF NOT EXISTS sessions (session TEXT PRIMARY KEY);
    CREATE TABLE IF NOT EXISTS withdrawn (participant TEXT PRIMARY KEY);
    CREATE TABLE IF NOT EXISTS cohorts (game TEXT PRIMARY KEY, allocated INTEGER NOT NULL)`);
  function transaction<T>(fn: () => T) {
    db.exec("BEGIN IMMEDIATE");
    try {
      const result = fn();
      db.exec("COMMIT");
      return result;
    } catch (error) { db.exec("ROLLBACK"); throw error; }
  }
  function load(player: string, id: string): Entry {
    const row = db.query("SELECT body FROM ballots WHERE id=? AND participant=?").get(id, key(player));
    if (!row) throw new Error("unknown panel assignment");
    return JSON.parse(String(row.body));
  }
  function update(player: string, id: string, change: (entry: Entry) => void) {
    transaction(() => {
      const entry = load(player, id);
      change(entry);
      db.query("UPDATE ballots SET body=? WHERE id=?").run(JSON.stringify(entry), id);
    });
  }
  function side(pair: PreferencePair, token: string): "baseline" | "candidate" {
    const { ballot, builds } = assignPreference(pair, secret);
    if (token !== ballot.A && token !== ballot.B) throw new Error("unknown build token");
    return builds[token === ballot.A ? "A" : "B"] === pair.baseline ? "baseline" : "candidate";
  }
  function enroll({ pair: input, baseline, candidate }: Assignment, consent: boolean) {
    if (consent !== true || !input.player.trim()) throw new Error("participant consent required");
    const { game, baseline: left, candidate: right, gains } = input;
    const pair = { game, baseline: left, candidate: right, gains, player: key(input.player) };
    const { ballot } = assignPreference(pair, secret);
    validateCareers(baseline, candidate);
    const split = Number(validation.has(game));
    const comparison = key([game, pair.player, ...[left, right].sort()]);
    const features = key(Object.keys(gains).sort());
    const schema = db.query("SELECT features FROM ballots LIMIT 1").get();
    if (schema && schema.features !== features) throw new Error("inconsistent preference features");
    if (db.query("SELECT 1 FROM ballots WHERE participant=? AND split<>?").get(pair.player, split)) throw new Error("panel player leakage");
    const prior = db.query("SELECT body FROM ballots WHERE comparison=?").get(comparison);
    if (prior) {
      const entry: Entry = JSON.parse(String(prior.body));
      if (assignPreference(entry.pair, secret).ballot.id !== ballot.id || key([baseline, candidate]) !== key([entry.baseline, entry.candidate])) {
        throw new Error("panel reassignment");
      }
    } else {
      if (plan) {
        db.query("INSERT OR IGNORE INTO cohorts VALUES (?,0)").run(game);
        if (!db.query("UPDATE cohorts SET allocated=allocated+1 WHERE game=? AND allocated<?").run(game, plan.playersPerGame).changes) throw new Error("cohort full");
      }
      db.query("INSERT INTO ballots VALUES (?,?,?,?,?,?)").run(ballot.id, pair.player, split, comparison, features,
        JSON.stringify({ pair, baseline, candidate, plays: [] }));
    }
    return ballot;
  }
  function record({ pair, plays }: Entry, play: Play) {
    side(pair, play.token);
    if (![play.started, play.ended].every(validTime) || play.ended <= play.started ||
        !play.session.trim() || !["completed", "quit"].includes(play.outcome)) throw new Error("invalid play session");
    const session = sessionKey(play.session);
    const next = { session, token: play.token, started: play.started, ended: play.ended, outcome: play.outcome };
    const prior = plays.find(p => p.session === session);
    if (prior && key(prior) === key(next)) return;
    if (prior || plays.some(p => p.started < play.ended && play.started < p.ended)) throw new Error("duplicate or overlapping session");
    plays.push(next);
    plays.sort((a, b) => a.started - b.started);
  }
  const panel = {
    enroll(input: Assignment, consent: boolean) { return transaction(() => enroll(input, consent)); },
    resolve(player: string, id: string, token: string) {
      const { pair } = load(player, id);
      return pair[side(pair, token)];
    },
    played(player: string, id: string, play: Play) { update(player, id, entry => record(entry, play)); },
    respond(player: string, response: Omit<PreferenceResponse, "player">) {
      update(player, response.id, entry => {
        if (entry.sealed !== undefined || entry.response || new Set(entry.plays.map(p => p.token)).size !== 2) throw new Error("expected both exposures and one answer");
        const { id, choice, replay, quitReasons } = response;
        const answer = { id, choice, replay, player: entry.pair.player, ...(quitReasons !== undefined && { quitReasons }) };
        readPreference(entry.pair, answer, secret);
        entry.response = answer;
      });
    },
    withdraw(player: string) { return db.query("DELETE FROM ballots WHERE participant=?").run(key(player)).changes; },
    report(watermark: number, groups?: ReturnType<typeof comparisonReport>) {
      if (!Number.isSafeInteger(watermark) || watermark < 0) throw new Error("invalid panel watermark");
      const votes: ReplaySample[][] = [[], []], returns: ReturnSample[][] = [[], []], quits: QuitSample[][] = [[], []];
      const counts = () => ({ played: 0, quit: 0, preferred: 0, intent: 0, returned: 0 });
      const totals = { baseline: counts(), candidate: counts(), enrolled: 0, paired: 0, answers: 0, ties: 0, followed: 0 };
      for (const row of db.query("SELECT body, split FROM ballots ORDER BY id").all()) {
        const { pair, baseline, candidate, plays, response, sealed, pending }: Entry = JSON.parse(String(row.body));
        const group = groups?.group(pair.game);
        if (group) {
          group.enrolled++;
          if (sealed === "lost") group.lost++;
          else if (pending) group.pending++;
        }
        const split = Number(row.split);
        totals.enrolled++;
        const seen = plays.filter(p => p.ended <= watermark).map(p => ({ ...p, role: side(pair, p.token) }));
        const a = seen.find(p => p.role === "baseline"), b = seen.find(p => p.role === "candidate");
        for (const p of [a, b]) if (p) {
          totals[p.role].played++;
          if (p.outcome === "quit") totals[p.role].quit++;
        }
        if (!a || !b) continue;
        totals.paired++;
        if (group) group.paired++;
        if (response) {
          totals.answers++;
          const { choice, replay } = readPreference(pair, response, secret);
          if (choice === "tie") totals.ties++; else totals[choice].preferred++;
          if (replay === "both" || replay === "candidate") totals.candidate.intent++;
          if (replay === "both" || replay === "baseline") totals.baseline.intent++;
          votes[split].push({ pair, baseline, candidate, response });
        }
        const start = Math.max(a.ended, b.ended), end = start + windowMs;
        if (end > watermark || (plan && (typeof sealed !== "number" || sealed > watermark))) continue;
        totals.followed++;
        const returned = { baseline: false, candidate: false };
        // Count an additional play completed within the fixed window, never
        // a crossover during the first pair or a late session.
        for (const p of seen) if (p.started >= start && p.ended <= end) returned[p.role] = true;
        if (group) group[returned.baseline ? returned.candidate ? "both" : "baselineOnly" : returned.candidate ? "candidateOnly" : "neither"]++;
        for (const p of [a, b]) if (returned[p.role]) totals[p.role].returned++;
        returns[split].push({ pair, baseline, candidate, returned });
        quits[split].push({ pair, baseline, candidate, quit: { baseline: a.outcome === "quit", candidate: b.outcome === "quit" } });
      }
      if (groups) for (const row of db.query("SELECT * FROM cohorts").all()) groups.group(String(row.game)).allocated = Number(row.allocated);
      const final = !groups || groups.results().every(r => r.stopped && r.decision !== "insufficient");
      function estimate<T extends { pair: PreferencePair }, M extends { validation: unknown }>(groups: T[][], fit: (train: T[], test: T[]) => M, passes: (m: M) => boolean) {
        if (!final) return { reason: "incomplete cohort", model: null };
        if (groups.some(rows => new Set(rows.map(r => r.pair.player)).size < minimumPlayers)) return { reason: "insufficient players", model: null };
        const model = fit(groups[0], groups[1]);
        const reason = !passes(model) ? "failed validation" : source === "synthetic" ? "synthetic" : !plan ? "requires live panel" : "eligible";
        return { reason, validation: model.validation, model: reason === "eligible" ? model : null };
      }
      const decisive = votes.every(rows => new Set(rows.filter(r => r.response.choice !== "tie").map(r => r.pair.player)).size >= minimumPlayers);
      const preferences = decisive ? estimate(votes, (a, b) => fitPreferences(a, b, secret), m => m.validation.accuracy > 0.5 && m.validation.brier < 0.25)
        : { reason: "missing decisive votes", model: null };
      const intent = votes[0].map(r => r.response.replay);
      const mixed = (n: number, count: number) => n > 0 && n < 2 * count;
      const beats = (m: Pick<ReturnType<typeof fitReplay>, "validation">) => m.validation.brier < m.validation.baselineBrier;
      const replay = mixed(intent.reduce((n, r) => n + (r === "both" ? 2 : r === "neither" ? 0 : 1), 0), intent.length)
        ? estimate(votes, (a, b) => fitReplay(a, b, secret), beats) : { reason: "missing intent contrast", model: null };
      const actual = mixed(returns[0].reduce((n, r) => n + Number(r.returned.baseline) + Number(r.returned.candidate), 0), returns[0].length)
        ? estimate(returns, fitReturns, beats) : { reason: "missing return contrast", model: null };
      const quit = mixed(quits[0].reduce((n, r) => n + Number(r.quit.baseline) + Number(r.quit.candidate), 0), quits[0].length)
        ? estimate(quits, fitQuits, beats) : { reason: "missing quit contrast", model: null };
      // A measured return takes precedence over a statement of intent. Freeze
      // this snapshot for a season; never send individual responses to a model.
      const model = actual.model ?? replay.model;
      const signals = { ...(preferences.model && { preferences: preferences.model }),
        ...((model || quit.model) && { psychology: { ...(model && { replay: model }), ...(quit.model && { quit: quit.model }) } }) };
      return { source, windowMs, totals, preferences, replay, actual, quit, signals };
    },
    close() { db.close(); },
  };
  return { panel, db, key, transaction, update, enroll, record, sessionKey };
}
