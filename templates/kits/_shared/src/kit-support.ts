import { og, math } from "@origingame/engine";
import type {
  Color,
  Entity,
  Quaternion,
  Result,
  SfxDesc,
  Sound,
  Vector3,
  WireValue,
  World,
} from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";

export function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));

export const position = (world: World, e: Entity) => must(world.get(e, og.Transform)).position;

// ── Semantic Audio ───────────────────────────────────────────────────────────

export type SfxVerb =
  | "shoot"
  | "laser"
  | "slash"
  | "hit"
  | "kill"
  | "jump"
  | "land"
  | "coin"
  | "pickup"
  | "hurt"
  | "shield"
  | "dash"
  | "build"
  | "upgrade"
  | "sell"
  | "card"
  | "match"
  | "beat"
  | "accent"
  | "miss"
  | "beacon"
  | "ui"
  | "win"
  | "lose"
  | "engine";

export interface PlaySfxOptions {
  /** Playback pitch multiplier (default 1). */
  readonly pitch?: number;
  /** Linear volume multiplier (default 1). */
  readonly gain?: number;
  /** Positive combo index smoothly raises pitch (up to +1 octave). */
  readonly combo?: number;
}

const SFX_SPECS: Readonly<Record<SfxVerb, SfxDesc>> = {
  shoot: { preset: "laser", seed: 11, pitch: 0.72, duration: 0.55, volume: 0.42 },
  laser: { preset: "laser", seed: 23, pitch: 1.25, duration: 0.75, volume: 0.4 },
  slash: { preset: "whoosh", seed: 7, pitch: 1.35, duration: 0.6, volume: 0.42 },
  hit: { preset: "hit", seed: 19, pitch: 1.05, duration: 0.7, volume: 0.45 },
  kill: { preset: "explosion", seed: 31, pitch: 1.15, duration: 0.68, volume: 0.48 },
  jump: { preset: "jump", seed: 5, pitch: 1.05, duration: 0.72, volume: 0.36 },
  land: { preset: "land", seed: 13, pitch: 0.95, duration: 0.65, volume: 0.34 },
  coin: { preset: "coin", seed: 17, pitch: 1.0, duration: 0.8, volume: 0.4 },
  pickup: { preset: "pickup", seed: 29, pitch: 1.05, duration: 0.82, volume: 0.4 },
  hurt: { preset: "hurt", seed: 41, pitch: 0.92, duration: 0.85, volume: 0.48 },
  shield: { preset: "powerup", seed: 47, pitch: 0.85, duration: 0.72, volume: 0.4 },
  dash: { preset: "whoosh", seed: 53, pitch: 1.65, duration: 0.45, volume: 0.38 },
  build: { preset: "door", seed: 59, pitch: 1.35, duration: 0.55, volume: 0.4 },
  upgrade: { preset: "levelup", seed: 61, pitch: 1.1, duration: 0.78, volume: 0.42 },
  sell: { preset: "coin", seed: 67, pitch: 0.82, duration: 0.7, volume: 0.36 },
  card: { preset: "whoosh", seed: 71, pitch: 2.1, duration: 0.28, volume: 0.32 },
  match: { preset: "pickup", seed: 73, pitch: 1.18, duration: 0.65, volume: 0.42 },
  beat: {
    seed: 79,
    volume: 0.4,
    layers: [
      { wave: "sine", freq: 150, freqEnd: 52, attack: 0.001, sustain: 0.015, decay: 0.085, punch: 0.9, gain: 0.85 },
      { wave: "triangle", freq: 920, attack: 0.001, sustain: 0.008, decay: 0.03, gain: 0.22 },
    ],
  },
  accent: {
    seed: 83,
    volume: 0.44,
    layers: [
      { wave: "triangle", freq: 660, arpAt: 0.025, arp: 1.5, attack: 0.002, sustain: 0.03, decay: 0.14, gain: 0.65 },
      { wave: "sine", freq: 220, freqEnd: 88, attack: 0.001, sustain: 0.02, decay: 0.1, punch: 0.6, gain: 0.5 },
    ],
  },
  miss: { preset: "error", seed: 89, pitch: 0.88, duration: 0.65, volume: 0.38 },
  beacon: { preset: "powerup", seed: 97, pitch: 1.18, duration: 1.05, volume: 0.45 },
  ui: { preset: "select", seed: 3, pitch: 1.05, duration: 0.55, volume: 0.32 },
  win: { preset: "levelup", seed: 101, pitch: 1.0, duration: 1.15, volume: 0.48 },
  lose: { preset: "death", seed: 103, pitch: 0.9, duration: 1.05, volume: 0.46 },
  engine: {
    seed: 107,
    volume: 0.28,
    layers: [
      { wave: "saw", freq: 72, freqEnd: 86, attack: 0.012, sustain: 0.09, decay: 0.09, lowpass: 340, q: 1.2, drive: 1.4, gain: 0.55 },
      { wave: "triangle", freq: 144, attack: 0.01, sustain: 0.08, decay: 0.08, lowpass: 480, gain: 0.3 },
    ],
  },
};

const SFX_VERBS = Object.keys(SFX_SPECS) as readonly SfxVerb[];

function sfxBankStore(world: World) {
  const scope = og.ui.scope(world, "kit-sfx");
  return { scope, bank: scope.writable<Partial<Record<SfxVerb, number>>>("bank", {}) };
}

/**
 * Pre-synthesise all shared semantic SFX handles once at startup (before the
 * shell's reset snapshot) so every verb plays with zero latency and identical
 * handles across world restores.
 */
export function warmKitSfx(world: World): void {
  const { scope, bank } = sfxBankStore(world);
  const current = scope.get(bank);
  let next: Record<string, number> | null = null;
  for (const verb of SFX_VERBS) {
    if (current[verb] !== undefined) continue;
    const created = og.audio.createSynthSound(world, SFX_SPECS[verb]);
    if (!created.ok) continue;
    if (next === null) next = { ...current };
    next[verb] = created.value as unknown as number;
  }
  if (next !== null) bank.set(next);
}

function resolveSfx(world: World, verb: SfxVerb): Sound | null {
  const { scope, bank } = sfxBankStore(world);
  const current = scope.get(bank);
  const existing = current[verb];
  if (existing !== undefined) return existing as unknown as Sound;
  const created = og.audio.createSynthSound(world, SFX_SPECS[verb]);
  if (!created.ok) return null;
  bank.set({ ...current, [verb]: created.value as unknown as number });
  return created.value;
}

/** Play a deterministic presentation-only synth SFX (no entity or world-hash impact). */
export function playSfx(world: World, verb: SfxVerb, opts?: PlaySfxOptions): void {
  const handle = resolveSfx(world, verb);
  if (handle === null) return;
  const combo = opts?.combo ?? 0;
  const comboScale = combo > 0 ? Math.min(2, Math.pow(1.06, Math.min(combo, 12))) : 1;
  const playbackRate = clamp((opts?.pitch ?? 1) * comboScale, 0.25, 4);
  const volume = clamp(opts?.gain ?? 1, 0, 2);
  og.audio.playFeedback(world, handle, { volume, playbackRate });
}

/** Default UI/action click shorthand; prefer semantic playSfx(world, verb, opts). */
export function sound(world: World): void {
  playSfx(world, "ui");
}

// ── Pure-Geometry VFX ────────────────────────────────────────────────────────

export type VfxEffect = "hit-spark" | "burst-ring" | "pickup-burst" | "slash-arc" | "beam-flash";

// Literal content IDs so static publish bundling retains every shared VFX asset.
const VFX_IDS: Readonly<Record<VfxEffect, string>> = {
  "hit-spark": "base/kit/vfx/hit-spark",
  "burst-ring": "base/kit/vfx/burst-ring",
  "pickup-burst": "base/kit/vfx/pickup-burst",
  "slash-arc": "base/kit/vfx/slash-arc",
  "beam-flash": "base/kit/vfx/beam-flash",
};

export interface SpawnVfxOptions {
  readonly scale?: number;
  readonly tint?: Color;
  readonly hue?: number;
  readonly quaternion?: Quaternion;
  /** Optional world-space endpoint (orients beam-flash from pos to `to` and sets its length param). */
  readonly to?: Vector3;
  readonly parent?: Entity;
  readonly params?: readonly number[];
  readonly delay?: number;
  readonly seed?: number;
  readonly emission?: number;
}

/**
 * Load every shared VFX once at startup (before the shell's reset snapshot):
 * the renderer makes a loaded effect's pipelines while the loading screen
 * shows (og.render.compile), not on the frame that first spawns one.
 */
export function warmKitVfx(world: World): void {
  for (const id of Object.values(VFX_IDS)) og.load.vfx(world, id);
}

/**
 * Spawn one of the shared pure-geometry VFX assets at `pos`.
 * Systems calling this must declare `og.Transform` and `og.Vfx` in `writes`
 * (plus `og.Parent` when passing `opts.parent`).
 */
export function spawnVfx(
  world: World,
  effect: VfxEffect,
  pos: Vector3,
  opts?: SpawnVfxOptions,
): Entity | null {
  const loaded = og.load.vfx(world, VFX_IDS[effect]);
  if (!loaded.ok) return null;
  let quaternion = opts?.quaternion;
  let params = opts?.params ? [...opts.params] : undefined;
  if (opts?.to) {
    const dx = opts.to.x - pos.x;
    const dy = opts.to.y - pos.y;
    const dz = opts.to.z - pos.z;
    const dist = math.sqrt(dx * dx + dy * dy + dz * dz);
    if (dist > 0.0001) {
      if (!quaternion) {
        const up = Math.abs(dy / dist) > 0.98 ? { x: 0, y: 0, z: 1 } : { x: 0, y: 1, z: 0 };
        quaternion = og.transform.lookAt(pos, opts.to, up);
      }
      if (!params) params = [dist];
    }
  }
  const spawned = og.vfx.spawn(world, {
    asset: loaded.value,
    position: pos,
    ...(quaternion ? { quaternion } : {}),
    ...(opts?.parent !== undefined ? { parent: opts.parent } : {}),
    ...(opts?.scale !== undefined ? { scale: opts.scale } : {}),
    ...(opts?.tint ? { tint: opts.tint } : {}),
    ...(opts?.hue !== undefined ? { hue: opts.hue } : {}),
    ...(opts?.emission !== undefined ? { emission: opts.emission } : {}),
    ...(params ? { params } : {}),
    ...(opts?.seed !== undefined ? { seed: opts.seed } : {}),
    ...(opts?.delay !== undefined ? { delay: opts.delay } : {}),
  });
  return spawned.ok ? spawned.value : null;
}

// ── Timed Floating Damage Numbers ────────────────────────────────────────────

export const DEFAULT_DAMAGE_NUMBER_TTL = 38;

export interface FloatingNumber extends DamageHit {
  /** Remaining simulation ticks before the number expires. */
  readonly ttl: number;
}

export interface PushDamageNumberInput {
  readonly id?: string;
  readonly entity?: number;
  readonly at?: string | Vector3;
  readonly amount: number;
  readonly color?: string;
  readonly kind?: string;
  readonly ttl?: number;
}

export function formatWorldPoint(pos: Vector3): string {
  return `${pos.x.toFixed(2)} ${pos.y.toFixed(2)} ${pos.z.toFixed(2)}`;
}

/** Append a floating number with a deterministic unique ID and tick TTL. */
export function pushDamageNumber(
  list: readonly FloatingNumber[],
  hit: PushDamageNumberInput,
  opts?: { readonly max?: number; readonly tick?: number },
): FloatingNumber[] {
  const tick = opts?.tick ?? 0;
  let id = hit.id;
  if (!id) {
    let seq = 0;
    while (list.some((item) => item.id === `n${tick}-${seq}`)) seq++;
    id = `n${tick}-${seq}`;
  }
  const at = typeof hit.at === "string"
    ? hit.at
    : hit.at
      ? formatWorldPoint(hit.at)
      : "0 0 0";
  const entry: FloatingNumber = {
    id,
    entity: hit.entity ?? 0,
    at,
    amount: hit.amount,
    ...(hit.color !== undefined ? { color: hit.color } : {}),
    ...(hit.kind !== undefined ? { kind: hit.kind } : {}),
    ttl: Math.max(1, hit.ttl ?? DEFAULT_DAMAGE_NUMBER_TTL),
  };
  const max = Math.max(1, opts?.max ?? 12);
  const next = [...list, entry];
  return next.length > max ? next.slice(next.length - max) : next;
}

/** Advance floating numbers by `ticks` (default 1) and drop expired entries. */
export function stepDamageNumbers(
  list: readonly FloatingNumber[],
  ticks = 1,
): FloatingNumber[] {
  if (list.length === 0) return [];
  const step = Math.max(1, ticks);
  const out: FloatingNumber[] = [];
  for (const item of list) {
    const ttl = item.ttl - step;
    if (ttl > 0) out.push({ ...item, ttl });
  }
  return out;
}

// ── Platform Store & High-Score Persistence ──────────────────────────────────

export type StorePollResult<T> =
  | { readonly done: false }
  | { readonly done: true; readonly ok: boolean; readonly value: T | null };

/** Begin an async platform store read. Returns a request ID (> 0), or 0 if unavailable/refused. */
export function loadStoreJson(world: World, key: string): number {
  const res = og.platform.storeGet(world, key);
  return res.ok ? res.value : 0;
}

/** Poll a platform store read started by `loadStoreJson`. Deterministic and safe headless. */
export function pollStoreJson<T = WireValue>(world: World, request: number): StorePollResult<T> {
  if (request <= 0) return { done: true, ok: false, value: null };
  const answer = og.platform.result(world, request);
  if (!answer) return { done: false };
  if (!answer.ok) return { done: true, ok: false, value: null };
  const payload = answer.data as { readonly value?: T | null } | null;
  return { done: true, ok: true, value: payload?.value ?? null };
}

/** Write a JSON-compatible WireValue to the platform store (last write wins). Returns request ID or 0. */
export function saveStoreJson(world: World, key: string, value: WireValue): number {
  const res = og.platform.storeSet(world, { key, value, revision: 0, create: false });
  return res.ok ? res.value : 0;
}

/** Start reading a persisted best score from the platform store. */
export function loadBestScore(world: World, key = "kit.best"): number {
  return loadStoreJson(world, key);
}

/** Poll a best-score read started by `loadBestScore` and merge with `current`. */
export function pollBestScore(
  world: World,
  request: number,
  current = 0,
  opts?: { readonly lowerIsBetter?: boolean },
): { readonly done: boolean; readonly best: number } {
  const polled = pollStoreJson<number | { readonly best?: number }>(world, request);
  if (!polled.done) return { done: false, best: current };
  const raw = typeof polled.value === "number"
    ? polled.value
    : typeof polled.value === "object" && polled.value !== null && typeof polled.value.best === "number"
      ? polled.value.best
      : null;
  if (raw === null || !Number.isFinite(raw)) return { done: true, best: current };
  if (opts?.lowerIsBetter) {
    const best = current > 0 ? Math.min(current, raw) : raw;
    return { done: true, best };
  }
  return { done: true, best: Math.max(current, raw) };
}

/** Compare `score` against `currentBest`, persisting the new record if improved. */
export function saveBestScore(
  world: World,
  score: number,
  currentBest = 0,
  key = "kit.best",
  opts?: { readonly lowerIsBetter?: boolean },
): { readonly best: number; readonly isNewBest: boolean; readonly request: number } {
  if (!Number.isFinite(score)) {
    return { best: currentBest, isNewBest: false, request: 0 };
  }
  const improved = opts?.lowerIsBetter
    ? score > 0 && (currentBest <= 0 || score < currentBest)
    : score > currentBest;
  const best = improved ? score : currentBest;
  const request = improved ? saveStoreJson(world, key, best) : 0;
  return { best, isNewBest: improved, request };
}
