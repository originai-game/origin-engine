import {
  og,
  defineComponent,
  defineEvent,
  defineResource,
  defineSystem,
  f32,
  i32,
  str,
  u32,
  type Color,
  type Entity,
  type Vector3,
  type World,
} from "@origingame/engine";
import {
  clamp,
  loadBestScore,
  must,
  playSfx,
  pollBestScore,
  saveBestScore,
  spawnVfx,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { KitFraming } from "./kit-framing.ts";
import { kitForm, kitView } from "./kit-config.ts";
import {
  BEAT_GRID_POOL,
  BEAT_TICKS,
  comboTier,
  EARLY_MISS_TICKS,
  FEVER_DURATION_TICKS,
  FEVER_MANUAL_MIN,
  formatSongTime,
  GOOD_TICKS,
  gradeFor,
  GREAT_TICKS,
  HOLD_RELEASE_GRACE,
  HOLD_TICK_INTERVAL,
  HORIZON_Z_3D,
  LANE_ACTIONS,
  LANE_COUNT,
  LANE_DEFAULT_KEYS,
  LANE_PITCHES,
  LANE_TINTS,
  LANE_X,
  LIFE_MISS_LOSS,
  loadChartNotes,
  MAX_LIFE,
  PERFECT_TICKS,
  SPEED_2D,
  SPEED_3D,
  STRIKE_Y_2D,
  STRIKE_Z_3D,
  TICK_RATE,
  TOP_Y_2D,
} from "./chart.ts";
import { playEmptyLaneTap, stepRhythmMusic, warmRhythmMusic } from "./music.ts";
import { rhythmHud, type RhythmTimingHit } from "./hud-state.ts";

export { ChartNoteRow } from "./schema/chart.ts";

const IS_2D = kitForm === "2d";
const BEST_SCORE_KEY = "kit.rhythm.best";
const TIMING_HIT_TTL = 110;
const TIMING_HIT_MAX = 8;
const VISIBLE_LOOKAHEAD_TICKS = 180;

const GOLD_TINT: Color = { r: 1.0, g: 0.86, b: 0.28 };
const FEVER_TINT: Color = { r: 1.0, g: 0.34, b: 0.78 };

const NoteSpec = defineComponent("RhythmNote", {
  index: u32(),
  targetTick: u32(),
  lane: u32(),
  kind: u32(),
  durationTicks: u32(),
  holdState: u32(), // 0 = approaching, 1 = actively holding
  holdTickAccum: u32(),
});

const RhythmUiEvent = defineEvent("RhythmUiEvent", {
  action: str(24),
  lane: u32(),
});

export function sendRhythmUi(world: World, action: string, lane = 0) {
  must(og.input.intent(world, RhythmUiEvent, { action, lane }));
}

const Run = defineResource("RhythmRun", {
  songTick: u32(),
  elapsed: f32(),
  durationTicks: u32(1860),
  totalNotes: u32(71),
  judged: u32(),
  hits: u32(),
  perfects: u32(),
  greats: u32(),
  goods: u32(),
  misses: u32(),
  accentHits: u32(),
  chordHits: u32(),
  holdStarts: u32(),
  holdsCompleted: u32(),
  holdTicks: u32(),
  combo: u32(),
  maxCombo: u32(),
  broken: u32(),
  score: u32(),
  accSum: u32(),
  life: u32(MAX_LIFE),
  fever: u32(),
  feverTriggers: u32(),
  feverTicks: u32(),
  feverMult: u32(1),
  judgeSeq: u32(),
  lastJudge: u32(), // 0=none, 1=perfect, 2=great, 3=good, 4=miss
  lastOffsetTicks: i32(),
  judgeTimer: u32(),
  multSeq: u32(),
  lastTotalMult: u32(1),
  flash0: u32(),
  flash1: u32(),
  flash2: u32(),
  flash3: u32(),
  tapHold0: u32(),
  tapHold1: u32(),
  tapHold2: u32(),
  tapHold3: u32(),
  uiHoldMask: u32(),
  ended: u32(), // 0=playing, 1=cleared, 2=failed
});

// Presentation-only cache for persisted high score + recent timing-bar ticks.
function bestScoreStore(world: World) {
  const scope = og.ui.scope(world, "rhythm-best");
  return {
    scope,
    cache: scope.writable<{ best: number; previous: number; newBest: boolean; req: number; loaded: boolean }>(
      "cache",
      { best: 0, previous: 0, newBest: false, req: 0, loaded: false },
    ),
  };
}

function syncBestScore(world: World): { best: number; previous: number; newBest: boolean } {
  const { scope, cache } = bestScoreStore(world);
  const cur = scope.get(cache);
  if (cur.loaded) return { best: cur.best, previous: cur.previous, newBest: cur.newBest };
  if (cur.req === 0) {
    const req = loadBestScore(world, BEST_SCORE_KEY);
    cache.set({ ...cur, req, loaded: req === 0 });
    return { best: cur.best, previous: cur.previous, newBest: cur.newBest };
  }
  const polled = pollBestScore(world, cur.req, cur.best);
  if (polled.done) {
    cache.set({ ...cur, best: polled.best, req: 0, loaded: true });
    return { best: polled.best, previous: cur.previous, newBest: cur.newBest };
  }
  return { best: cur.best, previous: cur.previous, newBest: cur.newBest };
}

function recordBestScore(world: World, score: number): { best: number; previous: number; isNewBest: boolean } {
  const { scope, cache } = bestScoreStore(world);
  const cur = scope.get(cache);
  const previous = cur.best;
  const saved = saveBestScore(world, score, previous, BEST_SCORE_KEY);
  cache.set({ ...cur, best: saved.best, previous, newBest: saved.isNewBest });
  return { best: saved.best, previous, isNewBest: saved.isNewBest };
}

function timingHistoryStore(world: World) {
  const scope = og.ui.scope(world, "rhythm-timing");
  return { scope, hits: scope.writable<readonly RhythmTimingHit[]>("hits", []) };
}

function stepTimingHistory(
  world: World,
  reset: boolean,
  additions: ReadonlyArray<{ id: string; judgement: string; offset: number }>,
): readonly RhythmTimingHit[] {
  const { scope, hits } = timingHistoryStore(world);
  const prev = reset ? [] : scope.get(hits);
  const next: RhythmTimingHit[] = [];
  for (const h of prev) {
    const ttl = h.ttl - 1;
    if (ttl > 0) {
      next.push({
        id: h.id,
        judgement: h.judgement,
        offset: h.offset,
        ttl,
        age: clamp(1 - ttl / TIMING_HIT_TTL, 0, 1),
      });
    }
  }
  for (const a of additions) {
    next.push({
      id: a.id,
      judgement: a.judgement,
      offset: clamp(a.offset, -1, 1),
      ttl: TIMING_HIT_TTL,
      age: 0,
    });
  }
  const trimmed = next.length > TIMING_HIT_MAX ? next.slice(next.length - TIMING_HIT_MAX) : next;
  hits.set(trimmed);
  return trimmed;
}

function receptorPos(lane: number): Vector3 {
  const x = LANE_X[lane] ?? 0;
  return IS_2D ? { x, y: STRIKE_Y_2D, z: 0.7 } : { x, y: 0.28, z: STRIKE_Z_3D };
}

function findFeverStatus(world: World, conductor: Entity | null): { entity: Entity; ticks: number } | null {
  if (conductor === null) return null;
  const entities = world.resource(og.AbilityEntities);
  if (entities.ok) {
    for (const s of entities.value.statuses) {
      if (!world.alive(s)) continue;
      const p = world.get(s, og.Parent);
      const st = world.get(s, og.Status);
      if (p.ok && p.value.entity === conductor && st.ok && st.value.kind === "fever") {
        return { entity: s, ticks: st.value.ticks };
      }
    }
  }
  const named = world.find("kit-fever-status");
  if (named !== null && world.alive(named)) {
    const st = world.get(named, og.Status);
    if (st.ok && st.value.kind === "fever") {
      return { entity: named, ticks: st.value.ticks };
    }
  }
  return null;
}

function activateFever(world: World, conductor: Entity | null, multStat: Entity | null, r: {
  fever: number;
  feverTriggers: number;
  feverMult: number;
}) {
  if (conductor === null || multStat === null) return;
  const st = must(world.spawn({ name: "kit-fever-status", parent: conductor, bare: true }));
  must(world.insert(st, og.Status, {
    kind: "fever",
    stacking: "refresh",
    ticks: FEVER_DURATION_TICKS,
    stacks: 1,
    maxStacks: 1,
    strength: 2,
    periodTicks: 60,
  }));
  const mod = must(world.spawn({ name: "kit-fever-mod", parent: st, bare: true }));
  must(world.insert(mod, og.Modifier, {
    stat: multStat,
    op: "multiply",
    amount: 1.0,
  }));
  r.fever = 0;
  r.feverTriggers++;
  r.feverMult = 2;
  og.camera.punch(world, 0.065);
  playSfx(world, "beacon", { pitch: 1.15, gain: 0.85 });
  for (let lane = 0; lane < LANE_COUNT; lane++) {
    spawnVfx(world, "burst-ring", receptorPos(lane), {
      scale: 0.78,
      tint: lane % 2 === 0 ? FEVER_TINT : GOLD_TINT,
    });
  }
  og.assert.reachable("fever activated");
}

function hideEntity(world: World, entity: Entity) {
  must(world.set(entity, og.Transform, {
    position: IS_2D ? { x: 0, y: 14, z: 0.5 } : { x: 0, y: -12, z: -34 },
    scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
  }));
}

function positionNote(world: World, entity: Entity, lane: number, deltaTicks: number, holding = false) {
  const x = LANE_X[lane] ?? 0;
  if (holding) {
    const pulse = 1.12;
    must(world.set(entity, og.Transform, {
      position: IS_2D ? { x, y: STRIKE_Y_2D, z: 0.55 } : { x, y: 0.14, z: STRIKE_Z_3D },
      scale: { x: pulse, y: pulse, z: pulse },
    }));
    return;
  }
  const dtSec = deltaTicks / TICK_RATE;
  if (IS_2D) {
    const y = STRIKE_Y_2D + dtSec * SPEED_2D;
    if (y > TOP_Y_2D || y < STRIKE_Y_2D - 2.4) {
      hideEntity(world, entity);
    } else {
      must(world.set(entity, og.Transform, {
        position: { x, y, z: 0.5 },
        scale: { x: 1, y: 1, z: 1 },
      }));
    }
  } else {
    const z = STRIKE_Z_3D - dtSec * SPEED_3D;
    if (z < HORIZON_Z_3D || z > STRIKE_Z_3D + 3.2) {
      hideEntity(world, entity);
    } else {
      const enter = clamp((z - HORIZON_Z_3D) / 2.2, 0.55, 1.0);
      must(world.set(entity, og.Transform, {
        position: { x, y: 0.08, z },
        scale: { x: enter, y: enter, z: enter },
      }));
    }
  }
}

function positionHoldTail(
  world: World,
  tail: Entity,
  lane: number,
  headDeltaTicks: number,
  durationTicks: number,
  holding: boolean,
) {
  const x = LANE_X[lane] ?? 0;
  const frontDelta = holding ? 0 : headDeltaTicks;
  const backDelta = headDeltaTicks + durationTicks;
  if (backDelta <= 0) {
    hideEntity(world, tail);
    return;
  }

  if (IS_2D) {
    const rawFront = STRIKE_Y_2D + (frontDelta / TICK_RATE) * SPEED_2D;
    const rawBack = STRIKE_Y_2D + (backDelta / TICK_RATE) * SPEED_2D;
    const yFront = Math.max(STRIKE_Y_2D - 1.5, rawFront);
    const yBack = Math.min(TOP_Y_2D, rawBack);
    const len = yBack - yFront;
    if (len <= 0.04 || yFront > TOP_Y_2D || yBack < STRIKE_Y_2D - 1.5) {
      hideEntity(world, tail);
      return;
    }
    must(world.set(tail, og.Transform, {
      position: { x, y: (yFront + yBack) * 0.5, z: 0.42 },
      scale: { x: holding ? 1.18 : 0.92, y: len, z: 1 },
    }));
  } else {
    const rawFront = STRIKE_Z_3D - (frontDelta / TICK_RATE) * SPEED_3D;
    const rawBack = STRIKE_Z_3D - (backDelta / TICK_RATE) * SPEED_3D;
    const zFront = Math.min(STRIKE_Z_3D + 1.8, rawFront);
    const zBack = Math.max(HORIZON_Z_3D, rawBack);
    const len = zFront - zBack;
    if (len <= 0.06 || zFront < HORIZON_Z_3D || zBack > STRIKE_Z_3D + 1.8) {
      hideEntity(world, tail);
      return;
    }
    must(world.set(tail, og.Transform, {
      position: { x, y: 0.08, z: (zFront + zBack) * 0.5 },
      scale: { x: holding ? 1.18 : 0.92, y: holding ? 1.25 : 1.0, z: len },
    }));
  }
}

function positionBeatBar(world: World, bar: Entity, deltaTicks: number, isMeasure: boolean) {
  const dtSec = deltaTicks / TICK_RATE;
  if (IS_2D) {
    const y = STRIKE_Y_2D + dtSec * SPEED_2D;
    if (y > TOP_Y_2D || y < STRIKE_Y_2D - 0.3) {
      hideEntity(world, bar);
    } else {
      must(world.set(bar, og.Transform, {
        position: { x: 0, y, z: 0.24 },
        scale: isMeasure ? { x: 1.04, y: 2.3, z: 1 } : { x: 1, y: 1, z: 1 },
      }));
    }
  } else {
    const z = STRIKE_Z_3D - dtSec * SPEED_3D;
    if (z < HORIZON_Z_3D || z > STRIKE_Z_3D + 0.25) {
      hideEntity(world, bar);
    } else {
      must(world.set(bar, og.Transform, {
        position: { x: 0, y: 0.025, z },
        scale: isMeasure ? { x: 1.03, y: 1.4, z: 2.3 } : { x: 1, y: 1, z: 1 },
      }));
    }
  }
}

function despawnHoldTail(world: World, noteIndex: number) {
  const tail = world.find(`hold-tail-${noteIndex}`);
  if (tail !== null && world.alive(tail)) {
    must(world.despawn(tail));
  }
}

function getFlash(r: { flash0: number; flash1: number; flash2: number; flash3: number }, lane: number): number {
  return lane === 0 ? r.flash0 : lane === 1 ? r.flash1 : lane === 2 ? r.flash2 : r.flash3;
}

function setFlash(r: { flash0: number; flash1: number; flash2: number; flash3: number }, lane: number, val: number) {
  if (lane === 0) r.flash0 = val;
  else if (lane === 1) r.flash1 = val;
  else if (lane === 2) r.flash2 = val;
  else r.flash3 = val;
}

function getTapHold(r: { tapHold0: number; tapHold1: number; tapHold2: number; tapHold3: number }, lane: number): number {
  return lane === 0 ? r.tapHold0 : lane === 1 ? r.tapHold1 : lane === 2 ? r.tapHold2 : r.tapHold3;
}

function setTapHold(r: { tapHold0: number; tapHold1: number; tapHold2: number; tapHold3: number }, lane: number, val: number) {
  if (lane === 0) r.tapHold0 = val;
  else if (lane === 1) r.tapHold1 = val;
  else if (lane === 2) r.tapHold2 = val;
  else r.tapHold3 = val;
}

function judgementKindName(code: number): string {
  if (code === 1) return "perfect";
  if (code === 2) return "great";
  if (code === 3) return "good";
  if (code === 4) return "miss";
  return "none";
}

function judgementLabelKey(code: number): string {
  if (code === 1) return "kit.rhythm.judge.perfect";
  if (code === 2) return "kit.rhythm.judge.great";
  if (code === 3) return "kit.rhythm.judge.good";
  if (code === 4) return "kit.rhythm.judge.miss";
  return "";
}

function nextChainStep(combo: number): { step: number; steps: number } {
  if (combo >= 24) return { step: 0, steps: 0 };
  if (combo >= 12) return { step: combo - 12, steps: 12 };
  if (combo >= 6) return { step: combo - 6, steps: 6 };
  return { step: combo, steps: 6 };
}

const Play = defineSystem("KitRhythm", {
  state: "session",
  value: "playing",
  reads: [og.Input, og.Audio, RhythmUiEvent, og.StatusTicked, og.AbilityEntities],
  writes: [Run, NoteSpec, ShellAction, og.Transform, og.Camera, og.Status, og.Modifier, og.Stat, og.Parent, og.Vfx],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  if (r.ended !== 0) return;

  const dt = time.scaledDt;
  const freshRun = r.songTick === 0 && r.judged === 0;
  if (dt > 0) {
    r.songTick++;
    r.elapsed += dt;
  }

  // Audio output latency compensation (0 headless; keeps A/V aligned on live hardware).
  const latencyTicks = clamp(og.audio.outputLatency(world) * TICK_RATE, 0, 9);
  const judgeTick = Math.max(0, r.songTick - Math.round(latencyTicks));

  const conductor = world.find("kit-conductor");
  const multStat = world.find("kit-conductor/score-mult");
  let feverStatus = findFeverStatus(world, conductor);

  // Step the deterministic 120 BPM multi-layer synthesized backing track.
  if (dt > 0) {
    stepRhythmMusic(world, r.songTick, r.durationTicks, feverStatus !== null);
  }

  // Track og.StatusTicked events from Fever Overdrive.
  for (const ev of world.events(og.StatusTicked)) {
    if (ev.kind === "fever") {
      r.feverTicks++;
      og.camera.punch(world, 0.022);
      spawnVfx(world, "burst-ring", receptorPos(r.feverTicks % LANE_COUNT), {
        scale: 0.62,
        tint: FEVER_TINT,
      });
    }
  }

  // Decay visual timers.
  if (r.judgeTimer > 0) r.judgeTimer--;
  for (let lane = 0; lane < LANE_COUNT; lane++) {
    const f = getFlash(r, lane);
    if (f > 0) setFlash(r, lane, f - 1);
    const th = getTapHold(r, lane);
    if (th > 0) setTapHold(r, lane, th - 1);
  }

  // Read lane presses & holds from keyboard/gamepad AND touch/UI intents.
  const laneTriggered = [false, false, false, false];
  let wantFever = og.input.isActionJustPressed(world, "kit.fever");
  for (let lane = 0; lane < LANE_COUNT; lane++) {
    if (og.input.isActionJustPressed(world, LANE_ACTIONS[lane]!)) {
      laneTriggered[lane] = true;
    }
  }
  for (const ev of world.events(RhythmUiEvent)) {
    if (ev.action === "tap-lane" && ev.lane < LANE_COUNT) {
      laneTriggered[ev.lane] = true;
      setTapHold(r, ev.lane, 6);
    } else if (ev.action === "lane-down" && ev.lane < LANE_COUNT) {
      laneTriggered[ev.lane] = true;
      r.uiHoldMask |= 1 << ev.lane;
    } else if (ev.action === "lane-up" && ev.lane < LANE_COUNT) {
      r.uiHoldMask &= ~(1 << ev.lane);
    } else if (ev.action === "fever") {
      wantFever = true;
    }
  }

  const laneHeld = [false, false, false, false];
  for (let lane = 0; lane < LANE_COUNT; lane++) {
    laneHeld[lane] =
      og.input.actionValue(world, LANE_ACTIONS[lane]!) > 0.5 ||
      (r.uiHoldMask & (1 << lane)) !== 0 ||
      getTapHold(r, lane) > 0;
  }

  // Sync Fever og.Status + og.Stat multiplier.
  if (wantFever && feverStatus === null && r.fever >= FEVER_MANUAL_MIN) {
    activateFever(world, conductor, multStat, r);
    feverStatus = findFeverStatus(world, conductor);
  }
  const statRes = multStat !== null ? world.get(multStat, og.Stat) : null;
  const statMult = statRes?.ok && statRes.value.value > 0 ? Math.round(statRes.value.value) : 1;
  r.feverMult = feverStatus !== null ? Math.max(2, statMult) : 1;

  // Gather active notes within the visible/judgeable lookahead window in chart index order.
  const activeNotes: Array<{
    entity: Entity;
    index: number;
    targetTick: number;
    lane: number;
    kind: number;
    durationTicks: number;
    holdState: number;
    holdTickAccum: number;
  }> = [];
  for (let i = 0; i < r.totalNotes; i++) {
    const e = world.find(`note-${i}`);
    if (e === null || !world.alive(e)) continue;
    const spec = world.get(e, NoteSpec);
    if (!spec.ok) continue;
    if (spec.value.holdState === 0 && spec.value.targetTick - r.songTick > VISIBLE_LOOKAHEAD_TICKS) {
      break;
    }
    activeNotes.push({
      entity: e,
      index: spec.value.index,
      targetTick: spec.value.targetTick,
      lane: spec.value.lane,
      kind: spec.value.kind,
      durationTicks: spec.value.durationTicks,
      holdState: spec.value.holdState,
      holdTickAccum: spec.value.holdTickAccum,
    });
  }

  const despawned = new Set<number>();
  const newTimingHits: Array<{ id: string; judgement: string; offset: number }> = [];
  let hitsThisTick = 0;

  // Evaluate lane presses against the earliest unhit approaching note in each lane.
  for (let lane = 0; lane < LANE_COUNT; lane++) {
    if (!laneTriggered[lane]) continue;

    let best: (typeof activeNotes)[number] | null = null;
    let bestAbs = 999999;
    for (const n of activeNotes) {
      if (n.lane !== lane || n.holdState !== 0 || despawned.has(n.index)) continue;
      const diff = judgeTick - n.targetTick;
      const abs = Math.abs(diff);
      if (abs <= EARLY_MISS_TICKS && abs < bestAbs) {
        best = n;
        bestAbs = abs;
      }
    }

    if (best === null) {
      // Tactile empty-lane tap feedback.
      setTapHold(r, lane, Math.max(getTapHold(r, lane), 4));
      playEmptyLaneTap(world, LANE_PITCHES[lane] ?? 1);
      continue;
    }

    const diff = judgeTick - best.targetTick; // negative = early, positive = late
    const abs = Math.abs(diff);
    r.judged++;
    r.judgeSeq++;
    r.lastOffsetTicks = diff;
    r.judgeTimer = 36;

    if (abs <= GOOD_TICKS) {
      hitsThisTick++;
      r.hits++;
      r.combo++;
      if (r.combo > r.maxCombo) r.maxCombo = r.combo;
      r.broken = 0;
      const isAccent = best.kind === 1;
      const isHold = best.durationTicks > 0;
      if (isAccent) r.accentHits++;

      let basePts = 100;
      let accWeight = 50;
      let feverGain = isAccent ? 8 : 5;
      let lifeGain = 0;
      let judgeCode = 3;

      if (abs <= PERFECT_TICKS) {
        r.perfects++;
        basePts = 300;
        accWeight = 100;
        feverGain = isAccent ? 20 : 12;
        lifeGain = 3;
        judgeCode = 1;
        og.assert.reachable("perfect hit");
      } else if (abs <= GREAT_TICKS) {
        r.greats++;
        basePts = 200;
        accWeight = 75;
        feverGain = isAccent ? 14 : 9;
        lifeGain = 2;
        judgeCode = 2;
        og.assert.reachable("great hit");
      } else {
        r.goods++;
      }

      if (isAccent) basePts = Math.round(basePts * 1.5);
      const totalMult = comboTier(r.combo) * r.feverMult;
      r.score += basePts * totalMult;
      r.accSum += accWeight;
      r.life = Math.min(MAX_LIFE, r.life + lifeGain);
      r.lastJudge = judgeCode;
      setFlash(r, lane, 12);

      newTimingHits.push({
        id: `th-${r.judgeSeq}`,
        judgement: judgementKindName(judgeCode),
        offset: diff / GOOD_TICKS,
      });

      if (feverStatus === null) {
        r.fever = Math.min(100, r.fever + feverGain);
        if (r.fever >= 100) {
          activateFever(world, conductor, multStat, r);
          feverStatus = findFeverStatus(world, conductor);
        }
      }

      const feverNow = feverStatus !== null;
      const fxPos = receptorPos(lane);
      spawnVfx(world, "hit-spark", fxPos, {
        scale: judgeCode === 1 || feverNow ? 0.85 : 0.52,
        tint: feverNow ? GOLD_TINT : LANE_TINTS[lane]!,
      });
      if (isAccent || (judgeCode === 1 && feverNow)) {
        spawnVfx(world, "burst-ring", fxPos, {
          scale: 0.68,
          tint: feverNow ? FEVER_TINT : GOLD_TINT,
        });
      }

      og.camera.punch(world, isAccent ? 0.045 : judgeCode === 1 ? 0.025 : 0.015);
      playSfx(world, isAccent ? "accent" : "hit", {
        pitch: LANE_PITCHES[lane] ?? 1,
        gain: isAccent ? 0.78 : judgeCode === 1 ? 0.64 : 0.52,
      });
      og.assert.reachable("note hit");

      if (isHold) {
        best.holdState = 1;
        best.holdTickAccum = 0;
        r.holdStarts++;
        must(world.set(best.entity, NoteSpec, { holdState: 1, holdTickAccum: 0 }));
        og.assert.reachable("hold started");
      } else {
        despawned.add(best.index);
        must(world.despawn(best.entity));
      }
    } else {
      // Way-too-early mistap inside EARLY_MISS_TICKS counts as a Miss.
      despawned.add(best.index);
      must(world.despawn(best.entity));
      if (best.durationTicks > 0) despawnHoldTail(world, best.index);
      r.misses++;
      r.broken = r.combo > 0 ? 1 : 0;
      r.combo = 0;
      r.lastJudge = 4;
      r.life = r.life > LIFE_MISS_LOSS ? r.life - LIFE_MISS_LOSS : 0;
      r.fever = r.fever > 10 ? r.fever - 10 : 0;
      newTimingHits.push({ id: `th-${r.judgeSeq}`, judgement: "miss", offset: -1 });
      og.camera.shake(world, 0.16);
      playSfx(world, "miss", { gain: 0.82 });
      og.assert.reachable("note missed");
    }
  }

  if (hitsThisTick >= 2) {
    r.chordHits++;
    og.assert.reachable("double chord hit");
  }

  // Step active holds, expire missed approaching notes, and update transforms.
  let activeHolds = 0;
  for (const n of activeNotes) {
    if (despawned.has(n.index)) continue;

    if (n.holdState === 1) {
      const endTick = n.targetTick + n.durationTicks;
      const remaining = endTick - judgeTick;
      const totalMult = comboTier(r.combo) * r.feverMult;

      if (remaining <= 0 || (!laneHeld[n.lane] && remaining <= HOLD_RELEASE_GRACE)) {
        // Hold completed cleanly!
        despawned.add(n.index);
        must(world.despawn(n.entity));
        despawnHoldTail(world, n.index);
        r.holdsCompleted++;
        r.score += 150 * totalMult;
        setFlash(r, n.lane, 12);
        if (feverStatus === null) {
          r.fever = Math.min(100, r.fever + 8);
          if (r.fever >= 100) {
            activateFever(world, conductor, multStat, r);
            feverStatus = findFeverStatus(world, conductor);
          }
        }
        spawnVfx(world, "burst-ring", receptorPos(n.lane), {
          scale: 0.7,
          tint: feverStatus !== null ? GOLD_TINT : LANE_TINTS[n.lane]!,
        });
        playSfx(world, "accent", { pitch: (LANE_PITCHES[n.lane] ?? 1) * 1.12, gain: 0.68 });
        og.assert.reachable("hold completed");
        continue;
      }

      if (!laneHeld[n.lane]) {
        // Released hold early -> drop combo & clear tail cleanly without double HP penalty.
        despawned.add(n.index);
        must(world.despawn(n.entity));
        despawnHoldTail(world, n.index);
        r.broken = r.combo > 0 ? 1 : 0;
        r.combo = 0;
        r.judgeSeq++;
        r.lastJudge = 4;
        r.lastOffsetTicks = 0;
        r.judgeTimer = 30;
        playSfx(world, "miss", { pitch: 0.85, gain: 0.55 });
        continue;
      }

      // Holding smoothly through sustain tail: award periodic bonus ticks + spark!
      activeHolds++;
      let accum = n.holdTickAccum + (dt > 0 ? 1 : 0);
      if (accum >= HOLD_TICK_INTERVAL) {
        accum = 0;
        r.holdTicks++;
        r.score += 40 * totalMult;
        setFlash(r, n.lane, 8);
        if (feverStatus === null) {
          r.fever = Math.min(100, r.fever + 3);
          if (r.fever >= 100) {
            activateFever(world, conductor, multStat, r);
            feverStatus = findFeverStatus(world, conductor);
          }
        }
        spawnVfx(world, "hit-spark", receptorPos(n.lane), {
          scale: 0.44,
          tint: feverStatus !== null ? GOLD_TINT : LANE_TINTS[n.lane]!,
        });
      }
      must(world.set(n.entity, NoteSpec, { holdTickAccum: accum }));
      positionNote(world, n.entity, n.lane, 0, true);
      const tail = world.find(`hold-tail-${n.index}`);
      if (tail !== null && world.alive(tail)) {
        positionHoldTail(world, tail, n.lane, n.targetTick - r.songTick + latencyTicks, n.durationTicks, true);
      }
      continue;
    }

    const judgeDelta = n.targetTick - judgeTick;
    if (judgeDelta < -GOOD_TICKS) {
      despawned.add(n.index);
      must(world.despawn(n.entity));
      if (n.durationTicks > 0) despawnHoldTail(world, n.index);
      r.judged++;
      r.misses++;
      r.broken = r.combo > 0 ? 1 : 0;
      r.combo = 0;
      r.judgeSeq++;
      r.lastJudge = 4;
      r.lastOffsetTicks = GOOD_TICKS + 1;
      r.judgeTimer = 36;
      r.life = r.life > LIFE_MISS_LOSS ? r.life - LIFE_MISS_LOSS : 0;
      r.fever = r.fever > 10 ? r.fever - 10 : 0;
      newTimingHits.push({ id: `th-${r.judgeSeq}`, judgement: "miss", offset: 1 });
      og.camera.shake(world, 0.16);
      playSfx(world, "miss", { gain: 0.82 });
      og.assert.reachable("note missed");
      continue;
    }

    const visualDelta = (n.targetTick - r.songTick) + latencyTicks;
    if (visualDelta > VISIBLE_LOOKAHEAD_TICKS) continue;
    positionNote(world, n.entity, n.lane, visualDelta, false);
    if (n.durationTicks > 0) {
      const tail = world.find(`hold-tail-${n.index}`);
      if (tail !== null && world.alive(tail)) {
        positionHoldTail(world, tail, n.lane, visualDelta, n.durationTicks, false);
      }
    }
  }

  // Update scrolling beat & measure grid lines synced to 120 BPM.
  const firstBeat = Math.floor((r.songTick - latencyTicks) / BEAT_TICKS);
  for (let k = 0; k < BEAT_GRID_POOL; k++) {
    const bar = world.find(`beat-bar-${k}`);
    if (bar === null || !world.alive(bar)) continue;
    const beatIdx = firstBeat + k;
    const visualDelta = beatIdx * BEAT_TICKS - r.songTick + latencyTicks;
    positionBeatBar(world, bar, visualDelta, beatIdx % 4 === 0);
  }

  // Animate receptors & hit-flashes per lane.
  const beatPhase = (r.songTick % BEAT_TICKS) / BEAT_TICKS;
  const beatPulse = beatPhase < 0.18 ? 1 + (1 - beatPhase / 0.18) * 0.08 : 1;
  for (let lane = 0; lane < LANE_COUNT; lane++) {
    const heldNow = laneHeld[lane]!;

    const rec = world.find(`receptor-${lane}`);
    if (rec !== null) {
      const flash = getFlash(r, lane);
      const s = heldNow ? 1.15 : flash > 0 ? 1.0 + (flash / 12) * 0.18 : beatPulse;
      must(world.set(rec, og.Transform, {
        scale: IS_2D ? { x: s, y: s, z: 1 } : { x: s, y: heldNow ? 0.84 : s, z: s },
      }));
    }

    const fl = world.find(`flash-${lane}`);
    if (fl !== null) {
      const flash = getFlash(r, lane);
      if (flash > 0) {
        const t = flash / 12;
        const sc = 0.78 + (1 - t) * 0.88;
        must(world.set(fl, og.Transform, {
          position: IS_2D
            ? { x: LANE_X[lane]!, y: STRIKE_Y_2D + (1 - t) * 0.25, z: 0.6 }
            : { x: LANE_X[lane]!, y: 0.12 + (1 - t) * 0.35, z: STRIKE_Z_3D },
          scale: { x: sc, y: sc * t, z: sc },
        }));
      } else {
        must(world.set(fl, og.Transform, {
          scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
        }));
      }
    }
  }

  const accuracy = r.judged > 0 ? r.accSum / r.judged : 100;
  const grade = gradeFor(accuracy, r.misses);
  const tier = comboTier(r.combo);
  const totalMult = tier * r.feverMult;
  if (totalMult !== r.lastTotalMult) {
    r.lastTotalMult = totalMult;
    r.multSeq++;
  }

  // Sync persisted high score & record on defeat or clear.
  let bestState = syncBestScore(world);
  if (r.life === 0) {
    r.ended = 2;
    const saved = recordBestScore(world, r.score);
    bestState = { best: saved.best, previous: saved.previous, newBest: saved.isNewBest };
    playSfx(world, "lose", { gain: 0.85 });
    og.assert.reachable("stage failed");
    finishKitRun(world, {
      won: false,
      title: "kit.rhythm.defeat",
      grade: "F",
      score: r.score,
      best: saved.best,
      stats: [
        { id: "score", name: "kit.rhythm.stat.score", value: r.score, best: saved.isNewBest },
        { id: "accuracy", name: "kit.rhythm.stat.accuracy", value: Math.round(accuracy * 10) / 10, best: false, decimals: 1 },
        { id: "maxCombo", name: "kit.rhythm.stat.maxCombo", value: r.maxCombo, best: false },
        { id: "misses", name: "kit.rhythm.stat.misses", value: r.misses, best: false },
      ],
    });
  } else if (r.judged >= r.totalNotes && activeHolds === 0) {
    r.ended = 1;
    const saved = recordBestScore(world, r.score);
    bestState = { best: saved.best, previous: saved.previous, newBest: saved.isNewBest };
    playSfx(world, "win", { gain: 0.9 });
    og.assert.reachable("song completed");
    finishKitRun(world, {
      won: true,
      title: "kit.rhythm.victory",
      grade,
      score: r.score,
      best: saved.best,
      stats: [
        { id: "score", name: "kit.rhythm.stat.score", value: r.score, best: saved.isNewBest },
        { id: "accuracy", name: "kit.rhythm.stat.accuracy", value: Math.round(accuracy * 10) / 10, best: accuracy >= 95, decimals: 1 },
        { id: "maxCombo", name: "kit.rhythm.stat.maxCombo", value: r.maxCombo, best: r.misses === 0 },
        { id: "perfects", name: "kit.rhythm.stat.perfects", value: r.perfects, best: false },
        { id: "misses", name: "kit.rhythm.stat.misses", value: r.misses, best: false },
      ],
    });
  }

  // Publish HUD presentation state.
  const durationSec = r.durationTicks / TICK_RATE;
  const feverActive = feverStatus !== null;
  const feverPct = feverActive
    ? clamp((feverStatus!.ticks / FEVER_DURATION_TICKS) * 100, 0, 100)
    : r.fever;
  const showJudge = r.judgeTimer > 0 && r.lastJudge > 0;
  const offsetMs = Math.round((r.lastOffsetTicks / TICK_RATE) * 1000);
  const timingWord = !showJudge || r.lastJudge === 4 || Math.abs(r.lastOffsetTicks) <= 1
    ? ""
    : r.lastOffsetTicks < 0 ? "early" : "late";
  const offsetText = !showJudge || r.lastJudge === 4
    ? ""
    : `${offsetMs >= 0 ? "+" : "−"}${Math.abs(offsetMs)} ms`;
  const mark = r.judged > 0 && r.misses === 0
    ? (r.perfects === r.judged ? "allPerfect" : "fullCombo")
    : "";
  const chain = nextChainStep(r.combo);
  const timingHits = stepTimingHistory(world, freshRun, newTimingHits);

  must(rhythmHud(world).set({
    elapsed: r.elapsed,
    duration: durationSec,
    progress: clamp(r.songTick / Math.max(1, r.durationTicks), 0, 1),
    elapsedText: formatSongTime(r.elapsed),
    durationText: formatSongTime(durationSec),
    score: r.score,
    bestScore: bestState.best,
    previousBest: bestState.previous,
    newBest: bestState.newBest,
    accuracyText: `${accuracy.toFixed(1)}%`,
    grade,
    combo: r.combo,
    maxCombo: r.maxCombo,
    broken: r.broken === 1 && showJudge,
    mark,
    multiplier: `×${totalMult}`,
    chainStep: chain.step,
    chainSteps: chain.steps,
    chainHit: r.multSeq,
    judgement: showJudge ? judgementKindName(r.lastJudge) : "none",
    judgementKey: showJudge ? judgementLabelKey(r.lastJudge) : "",
    timing: timingWord,
    offsetText,
    judgeHit: r.judgeSeq,
    counts: {
      perfect: r.perfects,
      great: r.greats,
      good: r.goods,
      miss: r.misses,
    },
    timingHits,
    life: r.life,
    lifeMax: MAX_LIFE,
    fever: Math.round(feverPct),
    feverActive,
    feverReady: !feverActive && r.fever >= FEVER_MANUAL_MIN,
    feverKey: og.input.glyph(world, "kit.fever")?.text ?? "Space",
    lanes: LANE_ACTIONS.map((action, index) => ({
      id: `lane-${index}`,
      index,
      key: og.input.glyph(world, action)?.text ?? LANE_DEFAULT_KEYS[index]!,
      held: laneHeld[index]!,
      flashed: getFlash(r, index) > 0,
    })),
  }));
});

export const kit = {
  resources: [Run],
  systems: [...og.systems.abilities, KitFraming, Play],
  start(world: World) {
    // Define 4-lane bindings (D/F/J/K + Arrow keys + Gamepad) and Fever Overdrive (Space).
    const laneBindings = [
      [{ control: "KeyD" }, { control: "ArrowLeft" }, { control: "pad.left" }, { control: "pad.x" }],
      [{ control: "KeyF" }, { control: "ArrowDown" }, { control: "pad.down" }, { control: "pad.a" }],
      [{ control: "KeyJ" }, { control: "ArrowUp" }, { control: "pad.up" }, { control: "pad.y" }],
      [{ control: "KeyK" }, { control: "ArrowRight" }, { control: "pad.right" }, { control: "pad.b" }],
    ] as const;

    for (let i = 0; i < LANE_COUNT; i++) {
      must(og.input.defineAction(world, {
        name: LANE_ACTIONS[i]!,
        label: `Lane ${i + 1}`,
        kind: "button",
        bindings: [...laneBindings[i]!],
      }));
    }
    must(og.input.defineAction(world, {
      name: "kit.fever",
      label: "Fever Overdrive",
      kind: "button",
      bindings: [{ control: "Space" }, { control: "pad.rightBumper" }, { control: "pad.leftBumper" }],
    }));

    // Configure view-appropriate highway camera (isometric-2.5d tuned for clear strike-line alignment).
    const camera = must(world.resource(og.Camera));
    camera.background = { r: 0.045, g: 0.06, b: 0.11 };
    camera.punchDecay = 12;
    if (kitView === "side-2d") {
      camera.orthographic = true;
      camera.height = 14;
      camera.position = { x: 0, y: 0, z: 20 };
      camera.lookAt({ x: 0, y: 0, z: 0 });
    } else if (kitView === "isometric-2.5d") {
      camera.orthographic = false;
      camera.fov = 36;
      camera.position = { x: 7.4, y: 11.4, z: 13.8 };
      camera.lookAt({ x: 0, y: 0.1, z: -4.6 });
    } else {
      camera.orthographic = false;
      camera.fov = 54;
      camera.position = { x: 0, y: 5.4, z: 9.2 };
      camera.lookAt({ x: 0, y: 0.2, z: -6.5 });
    }

    // Spawn Fever conductor + score-mult og.Stat (multiplied by Fever og.Status + og.Modifier).
    const conductor = must(world.spawn({ name: "kit-conductor", bare: true }));
    const multStat = must(world.spawn({ name: "kit-conductor/score-mult", parent: conductor, bare: true }));
    must(world.insert(multStat, og.Stat, { base: 1 }));

    // Load data-driven beat chart table and pre-instantiate all notes + hold tails so snapshot/reset is exact.
    const notes = loadChartNotes(world);
    const lanePrefabs = [
      must(og.load.prefab(world, "base/kit/note-0")),
      must(og.load.prefab(world, "base/kit/note-1")),
      must(og.load.prefab(world, "base/kit/note-2")),
      must(og.load.prefab(world, "base/kit/note-3")),
    ];
    const accentPrefab = must(og.load.prefab(world, "base/kit/note-accent"));
    const holdTailPrefab = must(og.load.prefab(world, "base/kit/hold-tail"));
    const beatBarPrefab = must(og.load.prefab(world, "base/kit/beat-bar"));

    let maxEndTick = 0;
    for (const n of notes) {
      const endTick = n.tick + n.durationTicks;
      if (endTick > maxEndTick) maxEndTick = endTick;
      const prefab = n.kind === 1 ? accentPrefab : lanePrefabs[n.lane]!;
      const entity = must(world.instantiate(prefab, { name: `note-${n.index}` }));
      must(world.insert(entity, NoteSpec, {
        index: n.index,
        targetTick: n.tick,
        lane: n.lane,
        kind: n.kind,
        durationTicks: n.durationTicks,
        holdState: 0,
        holdTickAccum: 0,
      }));
      positionNote(world, entity, n.lane, n.tick, false);

      if (n.durationTicks > 0) {
        const tail = must(world.instantiate(holdTailPrefab, { name: `hold-tail-${n.index}` }));
        positionHoldTail(world, tail, n.lane, n.tick, n.durationTicks, false);
      }
    }

    // Spawn scrolling beat/measure grid pool synced to 120 BPM.
    for (let k = 0; k < BEAT_GRID_POOL; k++) {
      const bar = must(world.instantiate(beatBarPrefab, { name: `beat-bar-${k}` }));
      positionBeatBar(world, bar, k * BEAT_TICKS, k % 4 === 0);
    }

    const r = must(world.resource(Run));
    r.totalNotes = notes.length;
    r.durationTicks = maxEndTick + 60;

    // Pre-synthesise 120 BPM backing track voices and begin high-score store fetch.
    warmRhythmMusic(world);
    syncBestScore(world);
    rhythmHud(world);
  },
  commands: {
    rhythm_tap: (world: World, args: readonly string[]) => {
      const lane = Number.parseInt(args[0] ?? "0", 10);
      if (Number.isFinite(lane) && lane >= 0 && lane < LANE_COUNT) {
        sendRhythmUi(world, "tap-lane", lane);
      }
    },
    rhythm_hold_down: (world: World, args: readonly string[]) => {
      const lane = Number.parseInt(args[0] ?? "0", 10);
      if (Number.isFinite(lane) && lane >= 0 && lane < LANE_COUNT) {
        sendRhythmUi(world, "lane-down", lane);
      }
    },
    rhythm_hold_up: (world: World, args: readonly string[]) => {
      const lane = Number.parseInt(args[0] ?? "0", 10);
      if (Number.isFinite(lane) && lane >= 0 && lane < LANE_COUNT) {
        sendRhythmUi(world, "lane-up", lane);
      }
    },
    rhythm_fever: (world: World) => sendRhythmUi(world, "fever", 0),
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const accuracy = r.judged > 0 ? Math.round((r.accSum / r.judged) * 10) / 10 : 100;
    const multStat = world.find("kit-conductor/score-mult");
    const statRes = multStat !== null ? world.get(multStat, og.Stat) : null;
    return {
      songTick: r.songTick,
      totalNotes: r.totalNotes,
      judged: r.judged,
      hits: r.hits,
      perfects: r.perfects,
      greats: r.greats,
      goods: r.goods,
      misses: r.misses,
      accentHits: r.accentHits,
      chordHits: r.chordHits,
      holdStarts: r.holdStarts,
      holdsCompleted: r.holdsCompleted,
      holdTicks: r.holdTicks,
      combo: r.combo,
      maxCombo: r.maxCombo,
      score: r.score,
      accuracy,
      life: r.life,
      fever: r.fever,
      feverTriggers: r.feverTriggers,
      feverTicks: r.feverTicks,
      feverMult: r.feverMult,
      statMult: statRes?.ok ? Math.round(statRes.value.value) : 1,
      ended: r.ended,
    };
  },
};
