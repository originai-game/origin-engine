// og.platform.best and og.platform.submitBest (IDL `platform`, host false):
// the player's best score under a store key, read once through
// og.platform.storeGet and written through og.platform.storeSet. What is
// known is kept in a presentation store (og.ui.scope `og.platform.best`, one
// store per key), outside the world's hash: a game shows a best, it never
// simulates with one.

import type { World } from "@origingame/engine";
import { calls, ui } from "./runtime.ts";

type W = { readonly id: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason: string };

interface Known {
  readonly best: number;
  /** The read in flight (0: none started, or answered). */
  readonly req: number;
  readonly loaded: boolean;
  /** `best` was offered before the stored one arrived and is not in the store yet. */
  readonly unsaved: boolean;
}

interface Desc {
  readonly lowerIsBetter?: boolean;
}

const EMPTY: Known = { best: 0, req: 0, loaded: false, unsaved: false };

function known(world: World, key: string) {
  const scope = ui.scope(world as unknown as W, "og.platform.best");
  const store = scope.writable<Known>(key, EMPTY);
  return { read: () => scope.get(store) as Known, write: (k: Known) => void store.set(k) };
}

/** A stored number, or an object's numeric `best`; null for anything else. */
function stored(data: unknown): number | null {
  const value = (data as { value?: unknown } | null)?.value ?? null;
  const raw = typeof value === "number"
    ? value
    : typeof value === "object" && value !== null && typeof (value as { best?: unknown }).best === "number"
      ? (value as { best: number }).best
      : null;
  return raw !== null && Number.isFinite(raw) ? raw : null;
}

/** Whether `score` beats `best` (0: no best yet). */
function beats(score: number, best: number, desc?: Desc): boolean {
  return desc?.lowerIsBetter ? score > 0 && (best <= 0 || score < best) : score > best;
}

const save = (world: World, key: string, score: number) =>
  void calls.platform.storeSet(world as unknown as W, { key, value: score, revision: 0, create: false } as never);

/** Start the read, or look for its answer: once it arrives the stored best and this session's are merged, and a session best that beats the stored one is written. */
function settle(world: World, key: string, desc?: Desc): Known {
  const { read, write } = known(world, key);
  const k = read();
  if (k.loaded) return k;
  if (k.req === 0) {
    // A call refused here (a read-only callback such as GameDesc.facts, too many calls waiting)
    // started nothing: the next call that may make one starts the read. A host that refuses
    // the read says so in its answer.
    const started = calls.platform.storeGet(world as unknown as W, key) as Got<number>;
    if (!started.ok) return k;
    const next = { ...k, req: started.value };
    write(next);
    return next;
  }
  const answer = calls.platform.result(world as unknown as W, k.req) as { ok: boolean; data: unknown } | null;
  if (!answer) return k;
  const raw = answer.ok ? stored(answer.data) : null;
  const ours = k.unsaved && (raw === null || beats(k.best, raw, desc));
  if (ours) save(world, key, k.best);
  const next = { best: ours || raw === null ? k.best : raw, req: 0, loaded: true, unsaved: false };
  write(next);
  return next;
}

export function best(world: World, key: string, desc?: Desc): { best: number; ready: boolean } {
  const k = settle(world, key, desc);
  return { best: k.best, ready: k.loaded };
}

export function submitBest(world: World, key: string, score: number, desc?: Desc): { best: number; previous: number; isNewBest: boolean } {
  const k = settle(world, key, desc);
  const previous = k.best;
  if (!Number.isFinite(score) || !beats(score, previous, desc)) return { best: previous, previous, isNewBest: false };
  // Until the stored best arrives the store keeps it: a write now could replace a better one.
  if (k.loaded) save(world, key, score);
  known(world, key).write({ ...k, best: score, unsaved: !k.loaded });
  return { best: score, previous, isNewBest: true };
}
