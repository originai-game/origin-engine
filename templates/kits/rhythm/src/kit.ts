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
  type Entity,
  type World,
} from "@origingame/engine";
import { clamp, must } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { KitFraming } from "./kit-framing.ts";
import { kitForm, kitView } from "./kit-config.ts";
import {
  BEAT_TICKS,
  comboTier,
  EARLY_MISS_TICKS,
  FEVER_DURATION_TICKS,
  FEVER_MANUAL_MIN,
  formatSongTime,
  GOOD_TICKS,
  gradeFor,
  GREAT_TICKS,
  HORIZON_Z_3D,
  LANE_ACTIONS,
  LANE_COUNT,
  LANE_DEFAULT_KEYS,
  LANE_PITCHES,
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
import { rhythmHud } from "./hud-state.ts";

export { ChartNoteRow } from "./schema/chart.ts";

const IS_2D = kitForm === "2d";

const NoteSpec = defineComponent("RhythmNote", {
  index: u32(),
  targetTick: u32(),
  lane: u32(),
  kind: u32(),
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
  durationTicks: u32(585),
  totalNotes: u32(24),
  judged: u32(),
  hits: u32(),
  perfects: u32(),
  greats: u32(),
  goods: u32(),
  misses: u32(),
  accentHits: u32(),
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
  ended: u32(), // 0=playing, 1=cleared, 2=failed
});

function playSfx(world: World, path: string, playbackRate = 1, volume = 1) {
  const s = og.load.sound(world, path);
  if (s.ok) {
    og.audio.playFeedback(world, s.value, { playbackRate, volume });
  }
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
  og.camera.punch(world, 0.06);
  playSfx(world, "base/kit/sfx-accent", 1.25, 0.9);
  og.assert.reachable("fever activated");
}

function positionNote(world: World, entity: Entity, lane: number, deltaTicks: number) {
  const x = LANE_X[lane] ?? 0;
  const dtSec = deltaTicks / TICK_RATE;
  if (IS_2D) {
    const y = STRIKE_Y_2D + dtSec * SPEED_2D;
    if (y > TOP_Y_2D || y < STRIKE_Y_2D - 2.4) {
      must(world.set(entity, og.Transform, {
        position: { x, y: 12, z: 0.5 },
        scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
      }));
    } else {
      must(world.set(entity, og.Transform, {
        position: { x, y, z: 0.5 },
        scale: { x: 1, y: 1, z: 1 },
      }));
    }
  } else {
    const z = STRIKE_Z_3D - dtSec * SPEED_3D;
    if (z < HORIZON_Z_3D || z > STRIKE_Z_3D + 3.2) {
      must(world.set(entity, og.Transform, {
        position: { x, y: -12, z: -34 },
        scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
      }));
    } else {
      const enter = clamp((z - HORIZON_Z_3D) / 2.2, 0.55, 1.0);
      must(world.set(entity, og.Transform, {
        position: { x, y: 0.08, z },
        scale: { x: enter, y: enter, z: enter },
      }));
    }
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

const Play = defineSystem("KitRhythm", {
  state: "session",
  value: "playing",
  reads: [og.Input, RhythmUiEvent, og.StatusTicked, og.AbilityEntities],
  writes: [Run, NoteSpec, ShellAction, og.Transform, og.Camera, og.Status, og.Modifier, og.Stat, og.Parent],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  if (r.ended !== 0) return;

  const dt = time.scaledDt;
  if (dt > 0) {
    r.songTick++;
    r.elapsed += dt;
  }

  const conductor = world.find("kit-conductor");
  const multStat = world.find("kit-conductor/score-mult");

  // Subtle metronome pulse on musical beats.
  if (dt > 0 && r.songTick % BEAT_TICKS === 0) {
    playSfx(world, "base/kit/sfx-beat", r.songTick % (BEAT_TICKS * 4) === 0 ? 1.25 : 1.0, 0.7);
  }

  // Track og.StatusTicked events from Fever Overdrive.
  for (const ev of world.events(og.StatusTicked)) {
    if (ev.kind === "fever") {
      r.feverTicks++;
      og.camera.punch(world, 0.02);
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

  // Read lane presses from keyboard/gamepad AND touch UI intents.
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
    } else if (ev.action === "fever") {
      wantFever = true;
    }
  }

  // Sync Fever og.Status + og.Stat multiplier.
  let feverStatus = findFeverStatus(world, conductor);
  if (wantFever && feverStatus === null && r.fever >= FEVER_MANUAL_MIN) {
    activateFever(world, conductor, multStat, r);
    feverStatus = findFeverStatus(world, conductor);
  }
  const statRes = multStat !== null ? world.get(multStat, og.Stat) : null;
  const statMult = statRes?.ok && statRes.value.value > 0 ? Math.round(statRes.value.value) : 1;
  r.feverMult = feverStatus !== null ? Math.max(2, statMult) : 1;

  // Gather active notes in deterministic chart index order.
  const activeNotes: Array<{ entity: Entity; index: number; targetTick: number; lane: number; kind: number }> = [];
  for (let i = 0; i < r.totalNotes; i++) {
    const e = world.find(`note-${i}`);
    if (e === null || !world.alive(e)) continue;
    const spec = world.get(e, NoteSpec);
    if (!spec.ok) continue;
    activeNotes.push({
      entity: e,
      index: spec.value.index,
      targetTick: spec.value.targetTick,
      lane: spec.value.lane,
      kind: spec.value.kind,
    });
  }

  const despawned = new Set<number>();

  // Evaluate lane presses against the earliest unhit note in each lane.
  for (let lane = 0; lane < LANE_COUNT; lane++) {
    if (!laneTriggered[lane]) continue;

    let best: (typeof activeNotes)[number] | null = null;
    let bestAbs = 999999;
    for (const n of activeNotes) {
      if (n.lane !== lane || despawned.has(n.index)) continue;
      const diff = r.songTick - n.targetTick;
      const abs = Math.abs(diff);
      if (abs <= EARLY_MISS_TICKS && abs < bestAbs) {
        best = n;
        bestAbs = abs;
      }
    }

    if (best === null) continue;

    const diff = r.songTick - best.targetTick; // negative = early, positive = late
    const abs = Math.abs(diff);
    despawned.add(best.index);
    must(world.despawn(best.entity));
    r.judged++;
    r.judgeSeq++;
    r.lastOffsetTicks = diff;
    r.judgeTimer = 36;

    if (abs <= GOOD_TICKS) {
      r.hits++;
      r.combo++;
      if (r.combo > r.maxCombo) r.maxCombo = r.combo;
      r.broken = 0;
      const isAccent = best.kind === 1;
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
        feverGain = isAccent ? 22 : 14;
        lifeGain = 3;
        judgeCode = 1;
        og.assert.reachable("perfect hit");
      } else if (abs <= GREAT_TICKS) {
        r.greats++;
        basePts = 200;
        accWeight = 75;
        feverGain = isAccent ? 16 : 10;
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

      if (feverStatus === null) {
        r.fever = Math.min(100, r.fever + feverGain);
        if (r.fever >= 100) {
          activateFever(world, conductor, multStat, r);
          feverStatus = findFeverStatus(world, conductor);
        }
      }

      og.camera.punch(world, isAccent ? 0.045 : judgeCode === 1 ? 0.025 : 0.015);
      playSfx(
        world,
        isAccent ? "base/kit/sfx-accent" : "base/kit/sfx-hit",
        LANE_PITCHES[lane] ?? 1,
        judgeCode === 1 ? 1.0 : 0.85,
      );
      og.assert.reachable("note hit");
    } else {
      // Way-too-early mistap inside EARLY_MISS_TICKS counts as a Miss.
      r.misses++;
      r.broken = r.combo > 0 ? 1 : 0;
      r.combo = 0;
      r.lastJudge = 4;
      r.life = r.life > LIFE_MISS_LOSS ? r.life - LIFE_MISS_LOSS : 0;
      r.fever = r.fever > 10 ? r.fever - 10 : 0;
      og.camera.shake(world, 0.16);
      playSfx(world, "base/kit/sfx-miss", 1, 0.9);
      og.assert.reachable("note missed");
    }
  }

  // Expire notes that passed beyond the late window and update transforms of remaining notes.
  for (const n of activeNotes) {
    if (despawned.has(n.index)) continue;
    const delta = n.targetTick - r.songTick;
    if (delta < -GOOD_TICKS) {
      despawned.add(n.index);
      must(world.despawn(n.entity));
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
      og.camera.shake(world, 0.16);
      playSfx(world, "base/kit/sfx-miss", 1, 0.9);
      og.assert.reachable("note missed");
      continue;
    }
    positionNote(world, n.entity, n.lane, delta);
  }

  // Animate receptors & hit-flashes per lane.
  const beatPhase = (r.songTick % BEAT_TICKS) / BEAT_TICKS;
  const beatPulse = beatPhase < 0.18 ? 1 + (1 - beatPhase / 0.18) * 0.07 : 1;
  const laneHeld = [false, false, false, false];
  for (let lane = 0; lane < LANE_COUNT; lane++) {
    const heldNow = og.input.actionValue(world, LANE_ACTIONS[lane]!) > 0.5 || getTapHold(r, lane) > 0;
    laneHeld[lane] = heldNow;

    const rec = world.find(`receptor-${lane}`);
    if (rec !== null) {
      const flash = getFlash(r, lane);
      const s = heldNow ? 1.14 : flash > 0 ? 1.0 + (flash / 12) * 0.18 : beatPulse;
      must(world.set(rec, og.Transform, {
        scale: IS_2D ? { x: s, y: s, z: 1 } : { x: s, y: heldNow ? 0.85 : s, z: s },
      }));
    }

    const fl = world.find(`flash-${lane}`);
    if (fl !== null) {
      const flash = getFlash(r, lane);
      if (flash > 0) {
        const t = flash / 12;
        const sc = 0.75 + (1 - t) * 0.85;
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

  // Check defeat (life depleted) or song completion.
  if (r.life === 0) {
    r.ended = 2;
    og.assert.reachable("stage failed");
    finishKitRun(world, {
      won: false,
      title: "kit.rhythm.defeat",
      grade: "F",
      score: r.score,
      best: r.score,
      stats: [
        { id: "score", name: "kit.rhythm.stat.score", value: r.score, best: false },
        { id: "accuracy", name: "kit.rhythm.stat.accuracy", value: Math.round(accuracy * 10) / 10, best: false, decimals: 1 },
        { id: "maxCombo", name: "kit.rhythm.stat.maxCombo", value: r.maxCombo, best: false },
        { id: "misses", name: "kit.rhythm.stat.misses", value: r.misses, best: false },
      ],
    });
  } else if (r.judged >= r.totalNotes) {
    r.ended = 1;
    og.assert.reachable("song completed");
    finishKitRun(world, {
      won: true,
      title: "kit.rhythm.victory",
      grade,
      score: r.score,
      best: r.score,
      stats: [
        { id: "score", name: "kit.rhythm.stat.score", value: r.score, best: true },
        { id: "accuracy", name: "kit.rhythm.stat.accuracy", value: Math.round(accuracy * 10) / 10, best: accuracy >= 90, decimals: 1 },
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
    : `${offsetMs >= 0 ? "+" : ""}${offsetMs} ms`;
  const mark = r.judged > 0 && r.misses === 0
    ? (r.perfects === r.judged ? "allPerfect" : "fullCombo")
    : "";

  must(rhythmHud(world).set({
    elapsed: r.elapsed,
    duration: durationSec,
    progress: clamp(r.songTick / Math.max(1, r.durationTicks), 0, 1),
    elapsedText: formatSongTime(r.elapsed),
    durationText: formatSongTime(durationSec),
    score: r.score,
    accuracyText: `${accuracy.toFixed(1)}%`,
    grade,
    combo: r.combo,
    maxCombo: r.maxCombo,
    broken: r.broken === 1 && showJudge,
    mark,
    multiplier: `×${totalMult}`,
    chainStep: tier >= 4 ? 0 : r.combo % 4,
    chainSteps: tier >= 4 ? 0 : 4,
    chainHit: r.multSeq,
    judgement: showJudge ? judgementKindName(r.lastJudge) : "none",
    judgementKey: showJudge ? judgementLabelKey(r.lastJudge) : "",
    timing: timingWord,
    offsetText,
    judgeHit: r.judgeSeq,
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

    // Configure view-appropriate highway camera.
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
      camera.fov = 34;
      camera.position = { x: 11.2, y: 11.8, z: 12.6 };
      camera.lookAt({ x: 0, y: 0.2, z: -4.2 });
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

    // Load data-driven beat chart table and pre-instantiate all note prefabs so snapshot/reset is exact.
    const notes = loadChartNotes(world);
    const lanePrefabs = [
      must(og.load.prefab(world, "base/kit/note-0")),
      must(og.load.prefab(world, "base/kit/note-1")),
      must(og.load.prefab(world, "base/kit/note-2")),
      must(og.load.prefab(world, "base/kit/note-3")),
    ];
    const accentPrefab = must(og.load.prefab(world, "base/kit/note-accent"));

    let maxTick = 0;
    for (const n of notes) {
      if (n.tick > maxTick) maxTick = n.tick;
      const prefab = n.kind === 1 ? accentPrefab : lanePrefabs[n.lane]!;
      const entity = must(world.instantiate(prefab, { name: `note-${n.index}` }));
      must(world.insert(entity, NoteSpec, {
        index: n.index,
        targetTick: n.tick,
        lane: n.lane,
        kind: n.kind,
      }));
      positionNote(world, entity, n.lane, n.tick);
    }

    const r = must(world.resource(Run));
    r.totalNotes = notes.length;
    r.durationTicks = maxTick + 30;

    // Preload presentation audio assets.
    og.load.sound(world, "base/kit/sfx-hit");
    og.load.sound(world, "base/kit/sfx-accent");
    og.load.sound(world, "base/kit/sfx-miss");
    og.load.sound(world, "base/kit/sfx-beat");

    rhythmHud(world);
  },
  commands: {
    rhythm_tap: (world: World, args: readonly string[]) => {
      const lane = Number.parseInt(args[0] ?? "0", 10);
      if (Number.isFinite(lane) && lane >= 0 && lane < LANE_COUNT) {
        sendRhythmUi(world, "tap-lane", lane);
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
