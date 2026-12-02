import {
  og,
  math,
  defineComponent,
  defineResource,
  defineSystem,
  f32,
  list,
  u32,
  type Color,
  type Entity,
  type World,
} from "@origingame/engine";
import {
  must,
  clamp,
  playSfx,
  spawnVfx,
  pushDamageNumber,
  stepDamageNumbers,
  loadBestScore,
  pollBestScore,
  saveBestScore,
  type PushDamageNumberInput,
} from "./kit-support.ts";
import { KitFraming } from "./kit-framing.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { kitForm, kitView } from "./kit-config.ts";
import { ShellAction } from "./shell-state.ts";
import { GemRow } from "./schema/gems.ts";
import {
  BOARD_CELLS,
  BOARD_SIZE,
  CELL_SIZE,
  EMPTY,
  GEM_COUNT,
  GEM_IDS,
  ICE_CRACK_BONUS,
  INITIAL_ICE_SLOTS,
  INITIAL_MOVES,
  NONE,
  SPECIAL_BOMB,
  SPECIAL_COL,
  SPECIAL_COLOR,
  SPECIAL_NONE,
  SPECIAL_ROW,
  STAR_MAX_SCORE,
  TARGET_SCORE,
  applyGravityAndRefill,
  areAdjacent,
  cellCol,
  cellIndex,
  cellRow,
  countIce,
  findValidSwap,
  generateInitialBoard,
  generateInitialIce,
  hasValidMove,
  resolveHammerHit,
  resolveMatches,
  shuffleBoard,
  specialKindFromName,
  wouldSwapMatch,
  type GemSpec,
  type MatchResolution,
} from "./board.ts";
import { PuzzleUiEvent, puzzleFxHud, puzzleHud } from "./hud-state.ts";

export { GemRow } from "./schema/gems.ts";

const IS_2D = kitForm === "2d";

const PHASE_IDLE = 0;
const PHASE_SWAPPING = 1;
const PHASE_BOUNCE_BACK = 2;
const PHASE_POPPING = 3;
const PHASE_FALLING = 4;

const BOOSTER_NONE = 0;
const BOOSTER_HAMMER = 1;

const SWAP_TICKS = 10;
const BOUNCE_TICKS = 10;
const POP_TICKS = 10;
const FALL_TICKS = 12;
const COMBO_DISPLAY_TICKS = 120;
const SHUFFLE_BANNER_TICKS = 75;
const IDLE_HINT_TICKS = 240;
const SQUASH_TICKS = 14;

const BEST_SCORE_KEY = "kit.puzzle.best";
const GEM_Y_3D = 0.48;

const COLOR_GOLD: Color = { r: 1.0, g: 0.90, b: 0.42 };
const COLOR_BOMB: Color = { r: 1.0, g: 0.44, b: 0.14 };
const COLOR_PRISM: Color = { r: 0.34, g: 0.96, b: 1.0 };
const COLOR_MAGENTA: Color = { r: 0.98, g: 0.32, b: 0.92 };
const COLOR_ICE: Color = { r: 0.62, g: 0.94, b: 1.0 };

const LAYER_GEM = 0;
const LAYER_SPECIAL = 1;
const LAYER_ICE = 2;

const BoardVisual = defineComponent("PuzzleBoardVisual", {
  layer: u32(0),
  slot: u32(0),
  kind: u32(0),
});

const Run = defineResource("PuzzleRun", {
  cells: list(u32(), BOARD_CELLS),
  specials: list(u32(), BOARD_CELLS),
  ice: list(u32(), BOARD_CELLS),
  popFlags: list(u32(), BOARD_CELLS),
  fallFrom: list(f32(), BOARD_CELLS),
  squashTick: list(u32(), BOARD_CELLS),
  squashKind: list(u32(), BOARD_CELLS),
  cursorRow: u32(2),
  cursorCol: u32(2),
  selected: u32(NONE),
  swapA: u32(NONE),
  swapB: u32(NONE),
  phase: u32(PHASE_IDLE),
  phaseTick: u32(0),
  cascadeStep: u32(0),
  score: u32(0),
  bestScore: u32(0),
  bestReq: u32(0),
  bestLoaded: u32(0),
  movesLeft: u32(INITIAL_MOVES),
  movesUsed: u32(0),
  iceLeft: u32(INITIAL_ICE_SLOTS.length),
  iceCracked: u32(0),
  combo: u32(0),
  maxCombo: u32(0),
  comboDisplayTicks: u32(0),
  matchesMade: u32(0),
  gemsCleared: u32(0),
  cascades: u32(0),
  specialsCreated: u32(0),
  specialsTriggered: u32(0),
  invalidSwaps: u32(0),
  shuffles: u32(0),
  shuffleBannerTicks: u32(0),
  idleTicks: u32(0),
  hintA: u32(NONE),
  hintB: u32(NONE),
  hintsShown: u32(0),
  hammerCount: u32(1),
  shuffleCount: u32(1),
  armedBooster: u32(BOOSTER_NONE),
  boostersUsed: u32(0),
  ended: u32(0),
  hitSeq: u32(0),
  animTick: u32(0),
  dragStartCell: u32(NONE),
  dragPointerId: u32(NONE),
  padAxisLatched: u32(0),
});

const GEM_PREFABS: readonly string[] = [
  "base/kit/gem-ruby",
  "base/kit/gem-sapphire",
  "base/kit/gem-emerald",
  "base/kit/gem-amber",
  "base/kit/gem-amethyst",
];

const GemCatalog = defineResource("PuzzleGemCatalog", {
  baseScores: list(u32(), GEM_COUNT),
  specialKinds: list(u32(), GEM_COUNT),
  specialBonuses: list(u32(), GEM_COUNT),
  colorR: list(f32(), GEM_COUNT),
  colorG: list(f32(), GEM_COUNT),
  colorB: list(f32(), GEM_COUNT),
});

function specsFromCatalog(cat: {
  readonly baseScores: readonly number[];
  readonly specialKinds: readonly number[];
  readonly specialBonuses: readonly number[];
  readonly colorR: readonly number[];
  readonly colorG: readonly number[];
  readonly colorB: readonly number[];
}): GemSpec[] {
  const specs: GemSpec[] = [];
  for (let i = 0; i < GEM_COUNT; i++) {
    const id = GEM_IDS[i]!;
    specs.push({
      id,
      nameKey: `kit.puzzle.gem.${id}`,
      prefab: GEM_PREFABS[i]!,
      shape: "",
      baseScore: cat.baseScores[i] ?? 50,
      specialKind: cat.specialKinds[i] ?? SPECIAL_ROW,
      specialBonus: cat.specialBonuses[i] ?? 150,
      colorR: cat.colorR[i] ?? 1,
      colorG: cat.colorG[i] ?? 1,
      colorB: cat.colorB[i] ?? 1,
    });
  }
  return specs;
}

function cellWorldPos(row: number, col: number, lift = 0): { x: number; y: number; z: number } {
  const x = (col - (BOARD_SIZE - 1) / 2) * CELL_SIZE;
  if (IS_2D) {
    const y = ((BOARD_SIZE - 1) / 2 - row) * CELL_SIZE;
    return { x, y, z: lift * 0.2 };
  }
  const z = (row - (BOARD_SIZE - 1) / 2) * CELL_SIZE;
  return { x, y: GEM_Y_3D + lift, z };
}

function tileWorldPos(row: number, col: number): { x: number; y: number; z: number } {
  const x = (col - (BOARD_SIZE - 1) / 2) * CELL_SIZE;
  if (IS_2D) {
    const y = ((BOARD_SIZE - 1) / 2 - row) * CELL_SIZE;
    return { x, y, z: 0 };
  }
  const z = (row - (BOARD_SIZE - 1) / 2) * CELL_SIZE;
  return { x, y: 0.0, z };
}

function raycastCell(world: World, screenX: number, screenY: number): number {
  const ray = must(world.resource(og.Camera)).screenToRay(screenX, screenY);
  let wx = 0;
  let wy = 0;
  let wz = 0;
  if (IS_2D) {
    if (Math.abs(ray.direction.z) < 0.0001) return NONE;
    const t = (0 - ray.origin.z) / ray.direction.z;
    if (t < 0) return NONE;
    wx = ray.origin.x + ray.direction.x * t;
    wy = ray.origin.y + ray.direction.y * t;
  } else {
    if (Math.abs(ray.direction.y) < 0.0001) return NONE;
    const t = (GEM_Y_3D - ray.origin.y) / ray.direction.y;
    if (t < 0) return NONE;
    wx = ray.origin.x + ray.direction.x * t;
    wz = ray.origin.z + ray.direction.z * t;
  }
  const fCol = wx / CELL_SIZE + (BOARD_SIZE - 1) / 2;
  const fRow = IS_2D
    ? (BOARD_SIZE - 1) / 2 - wy / CELL_SIZE
    : wz / CELL_SIZE + (BOARD_SIZE - 1) / 2;
  const col = Math.round(fCol);
  const row = Math.round(fRow);
  if (
    col < 0 ||
    col >= BOARD_SIZE ||
    row < 0 ||
    row >= BOARD_SIZE ||
    Math.abs(fCol - col) > 0.52 ||
    Math.abs(fRow - row) > 0.52
  ) {
    return NONE;
  }
  return cellIndex(row, col);
}

function easeInOut(t: number): number {
  const c = clamp(t, 0, 1);
  return c < 0.5 ? 2 * c * c : 1 - Math.pow(-2 * c + 2, 2) / 2;
}

function easeOutBounce(t: number): number {
  const c = clamp(t, 0, 1);
  if (c < 0.78) {
    const u = c / 0.78;
    return u * u;
  }
  const u = (c - 0.78) / 0.22;
  return 1 - 0.08 * math.sin(u * Math.PI);
}

function specialPrefabId(sp: number): string {
  if (sp === SPECIAL_BOMB) return "base/kit/special-bomb";
  if (sp === SPECIAL_COLOR) return "base/kit/special-color";
  return "base/kit/special-halo";
}

function clearIdleHint(r: { idleTicks: number; hintA: number; hintB: number }): void {
  r.idleTicks = 0;
  r.hintA = NONE;
  r.hintB = NONE;
}

function markSquash(
  squashTick: number[],
  squashKind: number[],
  slot: number,
  tick: number,
  kind: number,
): void {
  if (slot < 0 || slot >= BOARD_CELLS) return;
  squashTick[slot] = tick;
  squashKind[slot] = kind;
}

function startSwap(
  world: World,
  r: {
    phase: number;
    phaseTick: number;
    swapA: number;
    swapB: number;
    selected: number;
    dragStartCell: number;
    dragPointerId: number;
    idleTicks: number;
    hintA: number;
    hintB: number;
    armedBooster: number;
  },
  a: number,
  b: number,
) {
  r.swapA = a;
  r.swapB = b;
  r.selected = NONE;
  r.dragStartCell = NONE;
  r.dragPointerId = NONE;
  r.armedBooster = BOOSTER_NONE;
  clearIdleHint(r);
  r.phase = PHASE_SWAPPING;
  r.phaseTick = 0;
  playSfx(world, "card", { pitch: 1.18, gain: 0.75 });
}

function computeGrade(score: number, movesLeft: number): string {
  if (score >= STAR_MAX_SCORE || movesLeft >= 3) return "S";
  if (score >= TARGET_SCORE + 400 || movesLeft >= 2) return "A";
  return "B";
}

function computeSlotPose(
  r: {
    phase: number;
    phaseTick: number;
    swapA: number;
    swapB: number;
    selected: number;
    hintA: number;
    hintB: number;
    animTick: number;
    popFlags: readonly number[];
    fallFrom: readonly number[];
  },
  slot: number,
) {
  const swapProgress =
    r.phase === PHASE_SWAPPING
      ? easeInOut(r.phaseTick / SWAP_TICKS)
      : r.phase === PHASE_BOUNCE_BACK
        ? easeInOut(1 - r.phaseTick / BOUNCE_TICKS)
        : 0;
  const popProgress = r.phase === PHASE_POPPING ? clamp(r.phaseTick / POP_TICKS, 0, 1) : 0;
  const fallProgress = r.phase === PHASE_FALLING ? easeOutBounce(r.phaseTick / FALL_TICKS) : 1;

  let row = cellRow(slot);
  let col = cellCol(slot);
  let lift = 0;
  let scale = 1;

  if (r.phase === PHASE_SWAPPING || r.phase === PHASE_BOUNCE_BACK) {
    if (slot === r.swapA && r.swapB !== NONE) {
      row = row + (cellRow(r.swapB) - row) * swapProgress;
      col = col + (cellCol(r.swapB) - col) * swapProgress;
      lift = 0.24 * math.sin(swapProgress * Math.PI);
    } else if (slot === r.swapB && r.swapA !== NONE) {
      row = row + (cellRow(r.swapA) - row) * swapProgress;
      col = col + (cellCol(r.swapA) - col) * swapProgress;
    }
  } else if (r.phase === PHASE_POPPING && r.popFlags[slot]) {
    scale = popProgress < 0.3
      ? 1 + popProgress * 0.65
      : Math.max(0.02, 1.2 * (1 - (popProgress - 0.3) / 0.7));
    lift = popProgress * 0.25;
  } else if (r.phase === PHASE_FALLING) {
    const fromRow = r.fallFrom[slot] ?? row;
    if (fromRow !== row) {
      row = fromRow + (row - fromRow) * fallProgress;
    }
  }

  const isSelected = r.phase === PHASE_IDLE && r.selected === slot;
  const isHinted =
    r.phase === PHASE_IDLE &&
    r.selected === NONE &&
    r.hintA !== NONE &&
    r.hintB !== NONE &&
    (slot === r.hintA || slot === r.hintB);

  if (isSelected) {
    const pulse = 0.5 + 0.5 * math.sin(r.animTick * 0.14);
    lift += IS_2D ? 0 : 0.22 + 0.06 * pulse;
    scale *= 1.12 + 0.04 * pulse;
  } else if (isHinted) {
    const pulse = 0.5 + 0.5 * math.sin(r.animTick * 0.15);
    const partner = slot === r.hintA ? r.hintB : r.hintA;
    const dr = cellRow(partner) - row;
    const dc = cellCol(partner) - col;
    const nudge = 0.10 * pulse;
    row += dr * nudge;
    col += dc * nudge;
    lift += IS_2D ? 0 : 0.12 * pulse;
    scale *= 1.06 + 0.09 * pulse;
  } else if (!IS_2D && r.phase === PHASE_IDLE) {
    lift += 0.03 * math.sin(r.animTick * 0.05 + slot * 0.45);
  }

  return { pos: cellWorldPos(row, col, lift), scale };
}

const Play = defineSystem("KitPuzzlePlay", {
  state: "session",
  value: "playing",
  reads: [og.Input, og.Pointers, og.PointerDown, og.PointerUp, og.Camera, PuzzleUiEvent, GemCatalog],
  writes: [Run, ShellAction, og.Transform, og.Rng, og.Vfx],
}, (_q, _time, world) => {
  const r = must(world.resource(Run));
  if (r.ended) return;

  r.animTick++;
  if (r.comboDisplayTicks > 0) {
    r.comboDisplayTicks--;
    if (r.comboDisplayTicks === 0) r.combo = 0;
  }
  if (r.shuffleBannerTicks > 0) r.shuffleBannerTicks--;

  // Async platform store load for persisted best score.
  if (!r.bestLoaded) {
    if (r.bestReq === 0) {
      r.bestReq = loadBestScore(world, BEST_SCORE_KEY);
      if (r.bestReq === 0) r.bestLoaded = 1;
    } else {
      const polled = pollBestScore(world, r.bestReq, r.bestScore);
      if (polled.done) {
        r.bestScore = polled.best;
        r.bestLoaded = 1;
      }
    }
  }

  const specs = specsFromCatalog(must(world.resource(GemCatalog)));
  const newHits: PushDamageNumberInput[] = [];
  let squashTick = [...r.squashTick];
  let squashKind = [...r.squashKind];
  let squashDirty = false;

  const queueSquash = (slot: number, kind: number) => {
    markSquash(squashTick, squashKind, slot, r.animTick, kind);
    squashDirty = true;
  };

  const applyResolution = (res: MatchResolution, nextStep: number, fromHammer: boolean): void => {
    const cells = [...r.cells];
    const specials = [...r.specials];
    const ice = [...r.ice];

    r.cascadeStep = nextStep;
    r.combo = nextStep;
    if (r.combo > r.maxCombo) r.maxCombo = r.combo;
    r.comboDisplayTicks = COMBO_DISPLAY_TICKS;
    r.matchesMade++;
    r.gemsCleared += res.clearedCount;

    let crackedNow = 0;
    let firstIceIdx = -1;
    const popFlags = new Array<number>(BOARD_CELLS).fill(0);
    let burstCount = 0;

    for (let i = 0; i < BOARD_CELLS; i++) {
      if (!res.cleared[i]) continue;
      popFlags[i] = 1;
      if (ice[i]! > 0) {
        ice[i] = Math.max(0, ice[i]! - 1);
        crackedNow++;
        if (firstIceIdx < 0) firstIceIdx = i;
        const ip = cellWorldPos(cellRow(i), cellCol(i), IS_2D ? 0.1 : 0.25);
        spawnVfx(world, "hit-spark", ip, { tint: COLOR_ICE, scale: 1.15 });
      }
      if (burstCount < 6) {
        const k = cells[i]!;
        const sp = k >= 0 && k < specs.length ? specs[k]! : null;
        const tint: Color = sp
          ? { r: sp.colorR, g: sp.colorG, b: sp.colorB }
          : COLOR_GOLD;
        const gp = cellWorldPos(cellRow(i), cellCol(i), IS_2D ? 0.1 : 0.35);
        spawnVfx(world, "pickup-burst", gp, { tint, scale: 0.72 });
        burstCount++;
      }
    }

    const iceBonus = crackedNow * ICE_CRACK_BONUS;
    const stepPoints = res.totalScore + iceBonus;
    r.score += stepPoints;
    if (r.score > r.bestScore) r.bestScore = r.score;

    if (crackedNow > 0) {
      r.ice = ice;
      r.iceLeft = countIce(ice);
      r.iceCracked += crackedNow;
      playSfx(world, "coin", { pitch: 1.28, gain: 0.9 });
      og.assert.reachable("puzzle ice cracked");
      if (firstIceIdx >= 0) {
        const ip = cellWorldPos(cellRow(firstIceIdx), cellCol(firstIceIdx), IS_2D ? 0.25 : 0.85);
        r.hitSeq++;
        newHits.push({
          id: `ice-${r.hitSeq}`,
          entity: 0,
          at: { x: ip.x, y: ip.y + (IS_2D ? 0.28 : 0.18), z: ip.z },
          amount: iceBonus,
          kind: "heal",
        });
      }
    }

    if (nextStep >= 2) {
      r.cascades++;
      og.assert.reachable("puzzle cascade matched");
    }

    for (const sp of res.spawnedSpecials) {
      popFlags[sp.idx] = 0;
      specials[sp.idx] = sp.special;
      r.specialsCreated++;
      queueSquash(sp.idx, 2);
      const pos = cellWorldPos(cellRow(sp.idx), cellCol(sp.idx), IS_2D ? 0.15 : 0.45);
      const tint =
        sp.special === SPECIAL_COLOR
          ? COLOR_PRISM
          : sp.special === SPECIAL_BOMB
            ? COLOR_BOMB
            : COLOR_GOLD;
      spawnVfx(world, "pickup-burst", pos, { tint, scale: 1.2 });
      og.assert.reachable("puzzle special created");
    }
    if (res.spawnedSpecials.length > 0) {
      playSfx(world, "coin", { pitch: 1.15, gain: 0.92 });
    }

    let hasBigSpecial = false;
    for (let t = 0; t < res.triggeredSpecials.length; t++) {
      const idx = res.triggeredSpecials[t]!;
      const spKind = res.triggeredKinds[t]!;
      const row = cellRow(idx);
      const col = cellCol(idx);
      const spPos = cellWorldPos(row, col, IS_2D ? 0.15 : 0.5);
      if (spKind === SPECIAL_ROW) {
        const left = cellWorldPos(row, 0, IS_2D ? 0.15 : 0.5);
        const right = cellWorldPos(row, BOARD_SIZE - 1, IS_2D ? 0.15 : 0.5);
        spawnVfx(world, "beam-flash", left, { to: right, tint: COLOR_GOLD, scale: 1.1 });
        spawnVfx(world, "burst-ring", spPos, { tint: COLOR_GOLD, scale: 1.1 });
      } else if (spKind === SPECIAL_COL) {
        const top = cellWorldPos(0, col, IS_2D ? 0.15 : 0.5);
        const bottom = cellWorldPos(BOARD_SIZE - 1, col, IS_2D ? 0.15 : 0.5);
        spawnVfx(world, "beam-flash", top, { to: bottom, tint: COLOR_GOLD, scale: 1.1 });
        spawnVfx(world, "burst-ring", spPos, { tint: COLOR_GOLD, scale: 1.1 });
      } else if (spKind === SPECIAL_BOMB) {
        hasBigSpecial = true;
        spawnVfx(world, "burst-ring", spPos, { tint: COLOR_BOMB, scale: 1.65 });
      } else if (spKind === SPECIAL_COLOR) {
        hasBigSpecial = true;
        spawnVfx(world, "burst-ring", spPos, { tint: COLOR_PRISM, scale: 1.9 });
        spawnVfx(world, "pickup-burst", spPos, { tint: COLOR_MAGENTA, scale: 1.4 });
      }
    }

    if (res.triggeredSpecials.length > 0) {
      r.specialsTriggered += res.triggeredSpecials.length;
      playSfx(world, hasBigSpecial ? "beacon" : "accent", {
        combo: Math.max(0, nextStep - 1),
        gain: 1.05,
      });
      og.assert.reachable("puzzle special triggered");
    }

    r.specials = specials;
    r.popFlags = popFlags;
    r.phase = PHASE_POPPING;
    r.phaseTick = 0;
    clearIdleHint(r);

    if (fromHammer) {
      playSfx(world, "hit", { pitch: 1.05, gain: 1.0 });
      const hp = cellWorldPos(cellRow(res.focusIdx), cellCol(res.focusIdx), IS_2D ? 0.15 : 0.5);
      spawnVfx(world, "burst-ring", hp, { tint: COLOR_GOLD, scale: 1.1 });
    } else {
      playSfx(world, "match", { combo: nextStep });
    }

    const shakeTrauma = Math.min(
      0.52,
      0.10 + 0.08 * nextStep + (res.triggeredSpecials.length > 0 ? (hasBigSpecial ? 0.22 : 0.15) : 0),
    );
    og.camera.shake(world, shakeTrauma);

    r.hitSeq++;
    const fp = cellWorldPos(cellRow(res.focusIdx), cellCol(res.focusIdx), IS_2D ? 0.2 : 0.75);
    newHits.push({
      id: `score-${r.hitSeq}`,
      entity: 0,
      at: { x: fp.x, y: fp.y + (IS_2D ? 0.35 : 0.25), z: fp.z },
      amount: res.totalScore,
      kind: nextStep >= 2 || res.triggeredSpecials.length > 0 ? "crit" : "heal",
    });
  };

  const triggerResolution = (useSwapPivot: boolean): boolean => {
    const nextStep = r.cascadeStep + 1;
    const res = resolveMatches(
      r.cells,
      r.specials,
      specs,
      nextStep,
      useSwapPivot ? r.swapA : NONE,
      useSwapPivot ? r.swapB : NONE,
    );
    if (res.clearedCount === 0) return false;
    applyResolution(res, nextStep, false);
    return true;
  };

  const markBoosterUsed = () => {
    r.boostersUsed++;
    og.assert.reachable("puzzle booster used");
  };

  const triggerShuffleBooster = () => {
    if (r.phase !== PHASE_IDLE || r.shuffleCount === 0) return;
    const rng = must(world.resource(og.Rng));
    const shuffled = shuffleBoard([...r.cells], [...r.specials], rng);
    r.cells = shuffled.cells;
    r.specials = shuffled.specials;
    r.selected = NONE;
    r.armedBooster = BOOSTER_NONE;
    r.shuffleCount--;
    markBoosterUsed();
    r.shuffles++;
    r.shuffleBannerTicks = SHUFFLE_BANNER_TICKS;
    clearIdleHint(r);
    for (let i = 0; i < BOARD_CELLS; i++) queueSquash(i, 1);
    playSfx(world, "dash", { pitch: 1.15, gain: 0.9 });
  };

  const toggleHammerBooster = () => {
    if (r.phase !== PHASE_IDLE) return;
    if (r.armedBooster === BOOSTER_HAMMER) {
      r.armedBooster = BOOSTER_NONE;
      playSfx(world, "ui", { pitch: 0.85, gain: 0.7 });
      return;
    }
    if (r.hammerCount === 0) return;
    r.armedBooster = BOOSTER_HAMMER;
    r.selected = NONE;
    clearIdleHint(r);
    playSfx(world, "ui", { pitch: 1.25, gain: 0.85 });
  };

  const strikeWithHammer = (target: number) => {
    if (r.hammerCount === 0 || target === NONE || r.cells[target] === EMPTY) {
      r.armedBooster = BOOSTER_NONE;
      return;
    }
    r.hammerCount--;
    markBoosterUsed();
    r.armedBooster = BOOSTER_NONE;
    r.selected = NONE;
    r.dragStartCell = NONE;
    r.dragPointerId = NONE;
    r.cascadeStep = 0;
    const res = resolveHammerHit(r.cells, r.specials, specs, target);
    if (res.clearedCount > 0) {
      applyResolution(res, 1, true);
    }
  };

  // Process UI booster intents (deterministic input stream).
  for (const ev of world.events(PuzzleUiEvent)) {
    if (ev.action === "booster") {
      if (ev.value === "hammer") toggleHammerBooster();
      else if (ev.value === "shuffle") triggerShuffleBooster();
    }
  }

  if (r.phase === PHASE_IDLE) {
    let anyInput = false;

    if (og.input.isActionJustPressed(world, "kit.boosterHammer")) {
      anyInput = true;
      toggleHammerBooster();
    } else if (og.input.isActionJustPressed(world, "kit.boosterShuffle")) {
      anyInput = true;
      triggerShuffleBooster();
    }

    let dirR = 0;
    let dirC = 0;
    if (og.input.isActionJustPressed(world, "kit.up")) dirR = -1;
    else if (og.input.isActionJustPressed(world, "kit.down")) dirR = 1;
    else if (og.input.isActionJustPressed(world, "kit.left")) dirC = -1;
    else if (og.input.isActionJustPressed(world, "kit.right")) dirC = 1;
    else {
      const pad = og.input.actionVector(world, "kit.padMove");
      if (Math.abs(pad.x) > 0.55 || Math.abs(pad.y) > 0.55) {
        if (!r.padAxisLatched) {
          r.padAxisLatched = 1;
          if (Math.abs(pad.x) >= Math.abs(pad.y)) dirC = pad.x > 0 ? 1 : -1;
          else dirR = pad.y > 0 ? -1 : 1;
        }
      } else {
        r.padAxisLatched = 0;
      }
    }

    if (dirR !== 0 || dirC !== 0) {
      anyInput = true;
      if (r.selected !== NONE) {
        const sr = cellRow(r.selected);
        const sc = cellCol(r.selected);
        const nr = sr + dirR;
        const nc = sc + dirC;
        if (nr >= 0 && nr < BOARD_SIZE && nc >= 0 && nc < BOARD_SIZE) {
          const target = cellIndex(nr, nc);
          r.cursorRow = nr;
          r.cursorCol = nc;
          startSwap(world, r, r.selected, target);
        }
      } else {
        r.cursorRow = clamp(r.cursorRow + dirR, 0, BOARD_SIZE - 1);
        r.cursorCol = clamp(r.cursorCol + dirC, 0, BOARD_SIZE - 1);
      }
    } else if (og.input.isActionJustPressed(world, "kit.cancel")) {
      anyInput = true;
      if (r.armedBooster !== BOOSTER_NONE) {
        r.armedBooster = BOOSTER_NONE;
        playSfx(world, "ui", { pitch: 0.85, gain: 0.65 });
      } else if (r.selected !== NONE) {
        r.selected = NONE;
        playSfx(world, "ui", { pitch: 0.85, gain: 0.65 });
      }
    } else if (og.input.isActionJustPressed(world, "kit.select")) {
      anyInput = true;
      const cur = cellIndex(r.cursorRow, r.cursorCol);
      if (r.armedBooster === BOOSTER_HAMMER) {
        strikeWithHammer(cur);
      } else if (r.selected === NONE) {
        r.selected = cur;
        playSfx(world, "ui", { pitch: 1.08, gain: 0.65 });
      } else if (r.selected === cur) {
        r.selected = NONE;
        playSfx(world, "ui", { pitch: 0.85, gain: 0.6 });
      } else if (areAdjacent(r.selected, cur)) {
        startSwap(world, r, r.selected, cur);
      } else {
        r.selected = cur;
        playSfx(world, "ui", { pitch: 1.08, gain: 0.65 });
      }
    }

    if (r.phase === PHASE_IDLE) {
      // Multi-pointer-safe click/tap and touch swipe-to-swap: track active pointer ID.
      for (const ev of world.events(og.PointerDown)) {
        if (ev.button !== "left" && ev.button !== "none") continue;
        anyInput = true;
        const hit = raycastCell(world, ev.x, ev.y);
        if (hit === NONE) {
          r.selected = NONE;
          r.dragStartCell = NONE;
          r.dragPointerId = NONE;
          continue;
        }
        r.cursorRow = cellRow(hit);
        r.cursorCol = cellCol(hit);
        if (r.armedBooster === BOOSTER_HAMMER) {
          strikeWithHammer(hit);
          break;
        }
        r.dragStartCell = hit;
        r.dragPointerId = ev.id;
        if (r.selected === NONE) {
          r.selected = hit;
          playSfx(world, "ui", { pitch: 1.08, gain: 0.65 });
        } else if (r.selected === hit) {
          r.selected = NONE;
          playSfx(world, "ui", { pitch: 0.85, gain: 0.6 });
        } else if (areAdjacent(r.selected, hit)) {
          startSwap(world, r, r.selected, hit);
        } else {
          r.selected = hit;
          playSfx(world, "ui", { pitch: 1.08, gain: 0.65 });
        }
        break;
      }
      for (const ev of world.events(og.PointerUp)) {
        if (r.dragPointerId === NONE || ev.id === r.dragPointerId) {
          r.dragStartCell = NONE;
          r.dragPointerId = NONE;
        }
      }
      if (r.phase === PHASE_IDLE && r.dragStartCell !== NONE && r.dragPointerId !== NONE) {
        const ptrs = must(world.resource(og.Pointers));
        if (ptrs.down(r.dragPointerId)) {
          const pos = ptrs.position(r.dragPointerId);
          const dragHit = raycastCell(world, pos.x, pos.y);
          if (dragHit !== NONE && areAdjacent(r.dragStartCell, dragHit)) {
            anyInput = true;
            r.cursorRow = cellRow(dragHit);
            r.cursorCol = cellCol(dragHit);
            startSwap(world, r, r.dragStartCell, dragHit);
          }
        } else {
          r.dragStartCell = NONE;
          r.dragPointerId = NONE;
        }
      }
    }

    // 4-second idle hint highlight (clears immediately on any input).
    if (anyInput || r.phase !== PHASE_IDLE) {
      clearIdleHint(r);
    } else {
      r.idleTicks++;
      if (r.idleTicks >= IDLE_HINT_TICKS && r.hintA === NONE) {
        const suggested = findValidSwap(r.cells, r.specials);
        if (suggested !== null) {
          r.hintA = suggested[0];
          r.hintB = suggested[1];
          r.hintsShown++;
          og.assert.reachable("puzzle idle hint shown");
        }
      }
    }
  } else if (r.phase === PHASE_SWAPPING) {
    r.phaseTick++;
    if (r.phaseTick >= SWAP_TICKS) {
      const cells = [...r.cells];
      const specials = [...r.specials];
      if (wouldSwapMatch(cells, specials, r.swapA, r.swapB)) {
        const tmpK = cells[r.swapA]!;
        cells[r.swapA] = cells[r.swapB]!;
        cells[r.swapB] = tmpK;
        const tmpS = specials[r.swapA]!;
        specials[r.swapA] = specials[r.swapB]!;
        specials[r.swapB] = tmpS;
        r.cells = cells;
        r.specials = specials;
        if (r.movesLeft > 0) r.movesLeft--;
        r.movesUsed++;
        r.cascadeStep = 0;
        queueSquash(r.swapA, 1);
        queueSquash(r.swapB, 1);
        og.assert.reachable("puzzle valid swap");
        triggerResolution(true);
      } else {
        r.invalidSwaps++;
        r.phase = PHASE_BOUNCE_BACK;
        r.phaseTick = 0;
        playSfx(world, "miss", { pitch: 0.92, gain: 0.9 });
        og.camera.shake(world, 0.08);
        og.assert.reachable("puzzle invalid swap rejected");
      }
    }
  } else if (r.phase === PHASE_BOUNCE_BACK) {
    r.phaseTick++;
    if (r.phaseTick >= BOUNCE_TICKS) {
      queueSquash(r.swapA, 1);
      queueSquash(r.swapB, 1);
      r.swapA = NONE;
      r.swapB = NONE;
      r.phase = PHASE_IDLE;
      r.phaseTick = 0;
    }
  } else if (r.phase === PHASE_POPPING) {
    r.phaseTick++;
    if (r.phaseTick >= POP_TICKS) {
      const cells = [...r.cells];
      const specials = [...r.specials];
      const popFlags = [...r.popFlags];
      for (let i = 0; i < BOARD_CELLS; i++) {
        if (popFlags[i]) {
          cells[i] = EMPTY;
          specials[i] = SPECIAL_NONE;
          popFlags[i] = 0;
        }
      }
      const rng = must(world.resource(og.Rng));
      const refilled = applyGravityAndRefill(cells, specials, rng);
      r.cells = refilled.cells;
      r.specials = refilled.specials;
      r.fallFrom = refilled.fallFrom;
      r.popFlags = popFlags;
      r.swapA = NONE;
      r.swapB = NONE;
      r.phase = PHASE_FALLING;
      r.phaseTick = 0;
    }
  } else if (r.phase === PHASE_FALLING) {
    r.phaseTick++;
    if (r.phaseTick >= FALL_TICKS) {
      for (let i = 0; i < BOARD_CELLS; i++) {
        if (r.fallFrom[i] !== cellRow(i)) queueSquash(i, 1);
      }
      if (!triggerResolution(false)) {
        const won = r.score >= TARGET_SCORE && r.iceLeft === 0;
        if (won) {
          r.ended = 1;
          r.phase = PHASE_IDLE;
          const saved = saveBestScore(world, r.score, r.bestScore, BEST_SCORE_KEY);
          r.bestScore = saved.best;
          playSfx(world, "win");
          og.assert.reachable("puzzle goal reached");
          finishKitRun(world, {
            won: true,
            title: "kit.puzzle.victory",
            grade: computeGrade(r.score, r.movesLeft),
            score: r.score,
            best: saved.best,
            stats: [
              { id: "score", name: "kit.puzzle.stat.score", value: r.score, best: saved.isNewBest },
              { id: "movesLeft", name: "kit.puzzle.stat.movesLeft", value: r.movesLeft, best: false },
              { id: "iceCleared", name: "kit.puzzle.stat.iceCleared", value: r.iceCracked, best: false },
              { id: "bestCombo", name: "kit.puzzle.stat.bestCombo", value: r.maxCombo, best: false },
              { id: "gemsCleared", name: "kit.puzzle.stat.gemsCleared", value: r.gemsCleared, best: false },
              { id: "specials", name: "kit.puzzle.stat.specials", value: r.specialsTriggered, best: false },
            ],
          });
        } else if (r.movesLeft === 0) {
          r.ended = 2;
          r.phase = PHASE_IDLE;
          const saved = saveBestScore(world, r.score, r.bestScore, BEST_SCORE_KEY);
          r.bestScore = saved.best;
          playSfx(world, "lose");
          og.assert.reachable("puzzle out of moves");
          finishKitRun(world, {
            won: false,
            title: "kit.puzzle.defeat",
            grade: "C",
            score: r.score,
            best: saved.best,
            stats: [
              { id: "score", name: "kit.puzzle.stat.score", value: r.score, best: saved.isNewBest },
              { id: "iceCleared", name: "kit.puzzle.stat.iceCleared", value: r.iceCracked, best: false },
              { id: "bestCombo", name: "kit.puzzle.stat.bestCombo", value: r.maxCombo, best: false },
              { id: "gemsCleared", name: "kit.puzzle.stat.gemsCleared", value: r.gemsCleared, best: false },
            ],
          });
        } else {
          if (!hasValidMove(r.cells, r.specials)) {
            const rng = must(world.resource(og.Rng));
            const shuffled = shuffleBoard([...r.cells], [...r.specials], rng);
            r.cells = shuffled.cells;
            r.specials = shuffled.specials;
            r.shuffles++;
            r.shuffleBannerTicks = SHUFFLE_BANNER_TICKS;
            playSfx(world, "dash", { pitch: 1.05, gain: 0.85 });
            og.assert.reachable("puzzle board shuffled");
          }
          r.phase = PHASE_IDLE;
          r.phaseTick = 0;
        }
      }
    }
  }

  if (squashDirty) {
    r.squashTick = squashTick;
    r.squashKind = squashKind;
  }

  // Update cursor, selection ring, and idle hint ring indicators.
  const cursorEntity = world.find("kit-cursor");
  if (cursorEntity !== null) {
    const cp = tileWorldPos(r.cursorRow, r.cursorCol);
    const cPulse = 1 + 0.025 * math.sin(r.animTick * 0.12);
    must(world.set(cursorEntity, og.Transform, {
      position: cp,
      scale: IS_2D ? { x: cPulse, y: cPulse, z: 1 } : { x: cPulse, y: 1, z: cPulse },
    }));
  }

  const selectEntity = world.find("kit-select");
  if (selectEntity !== null) {
    if (r.selected !== NONE && r.phase === PHASE_IDLE) {
      const sp = tileWorldPos(cellRow(r.selected), cellCol(r.selected));
      const sPulse = 1 + 0.05 * math.sin(r.animTick * 0.16);
      must(world.set(selectEntity, og.Transform, {
        position: sp,
        scale: IS_2D ? { x: sPulse, y: sPulse, z: 1 } : { x: sPulse, y: 1, z: sPulse },
      }));
    } else {
      must(world.set(selectEntity, og.Transform, {
        position: { x: 0, y: -30, z: 0 },
        scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
      }));
    }
  }

  const hintVisible = r.phase === PHASE_IDLE && r.selected === NONE && r.hintA !== NONE && r.hintB !== NONE;
  const hintSlots = [
    { name: "kit-hint-a", slot: r.hintA },
    { name: "kit-hint-b", slot: r.hintB },
  ];
  for (const h of hintSlots) {
    const existing = world.find(h.name);
    if (!hintVisible || h.slot === NONE) {
      if (existing !== null) {
        must(world.set(existing, og.Transform, {
          position: { x: 0, y: -30, z: 0 },
          scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
        }));
      }
      continue;
    }
    const hp = tileWorldPos(cellRow(h.slot), cellCol(h.slot));
    const hPulse = 1 + 0.07 * math.sin(r.animTick * 0.15);
    const scale = IS_2D ? { x: hPulse, y: hPulse, z: 1 } : { x: hPulse, y: 1, z: hPulse };
    if (existing === null) {
      const asset = must(og.load.prefab(world, "base/kit/hint-ring"));
      must(world.instantiate(asset, { name: h.name, position: hp, scale }));
    } else {
      must(world.set(existing, og.Transform, { position: hp, scale }));
    }
  }

  // Update HUD stores only on change so PuzzleGoals/PuzzleBoosters never thrash while idle.
  const scope = og.ui.scope(world, "kit");
  const hudStore = puzzleHud(world);
  const prevHud = scope.get(hudStore);
  const nextProgress = clamp(r.score / STAR_MAX_SCORE, 0, 1);
  const nextShuffled = r.shuffleBannerTicks > 0;
  const nextArmed = r.armedBooster === BOOSTER_HAMMER ? "hammer" : "";
  const nextCanUse = r.phase === PHASE_IDLE && r.ended === 0;
  if (
    prevHud.score !== r.score ||
    prevHud.bestScore !== r.bestScore ||
    prevHud.movesLeft !== r.movesLeft ||
    prevHud.iceLeft !== r.iceLeft ||
    prevHud.shuffled !== nextShuffled ||
    prevHud.armedBooster !== nextArmed ||
    prevHud.hammerCount !== r.hammerCount ||
    prevHud.shuffleCount !== r.shuffleCount ||
    prevHud.canUseBooster !== nextCanUse
  ) {
    must(hudStore.set({
      score: r.score,
      bestScore: r.bestScore,
      target: TARGET_SCORE,
      starMax: STAR_MAX_SCORE,
      progress: nextProgress,
      movesLeft: r.movesLeft,
      movesMax: INITIAL_MOVES,
      iceLeft: r.iceLeft,
      iceTotal: INITIAL_ICE_SLOTS.length,
      shuffled: nextShuffled,
      armedBooster: nextArmed,
      hammerCount: r.hammerCount,
      shuffleCount: r.shuffleCount,
      canUseBooster: nextCanUse,
    }));
  }

  // Update timed floating scores (38-tick TTL) and combo meter independently.
  const fxStore = puzzleFxHud(world);
  const prevFx = scope.get(fxStore);
  const comboActive = r.combo >= 1 && r.comboDisplayTicks > 0;
  const nextComboCount = comboActive ? r.combo : 0;
  const nextComboRemaining = comboActive
    ? Math.round((r.comboDisplayTicks / COMBO_DISPLAY_TICKS) * 20) / 20
    : -1;
  const fxNeedsStep =
    prevFx.hits.length > 0 ||
    newHits.length > 0 ||
    prevFx.comboCount !== nextComboCount ||
    prevFx.comboRemaining !== nextComboRemaining;
  if (fxNeedsStep) {
    let nextHits = stepDamageNumbers(prevFx.hits, 1);
    for (const h of newHits) {
      nextHits = pushDamageNumber(nextHits, h, { max: 12, tick: r.animTick });
    }
    must(fxStore.set({
      comboCount: nextComboCount,
      comboMultiplier: comboActive ? r.combo : 1,
      comboRemaining: nextComboRemaining,
      comboState: comboActive ? "active" : "idle",
      hits: nextHits,
    }));
  }
});

const SyncGems = defineSystem("KitPuzzleSyncGems", {
  state: "session",
  value: "playing",
  after: ["KitPuzzlePlay"],
  reads: [Run, GemCatalog],
  writes: [BoardVisual, og.Transform],
}, (q, _time, world) => {
  const r = must(world.resource(Run));
  const specs = specsFromCatalog(must(world.resource(GemCatalog)));

  const existingGems = new Map<number, { entity: Entity; kind: number }>();
  const existingSpecials = new Map<number, { entity: Entity; kind: number }>();
  const existingIce = new Map<number, Entity>();

  for (const arch of q.archetypes()) {
    const col = arch.column(BoardVisual);
    for (let i = 0; i < arch.count; i++) {
      const e = arch.entity(i) as Entity;
      const layer = col.layer[i]!;
      const slot = col.slot[i]!;
      const kind = col.kind[i]!;
      if (layer === LAYER_GEM) existingGems.set(slot, { entity: e, kind });
      else if (layer === LAYER_SPECIAL) existingSpecials.set(slot, { entity: e, kind });
      else if (layer === LAYER_ICE) existingIce.set(slot, e);
    }
  }

  for (let slot = 0; slot < BOARD_CELLS; slot++) {
    const kind = r.cells[slot]!;
    const sp = r.specials[slot]!;
    const curGem = existingGems.get(slot);
    const { pos, scale } = computeSlotPose(r, slot);
    const angle = IS_2D ? 0 : r.animTick * 0.015 + slot * 0.35;
    const quat = IS_2D
      ? { x: 0, y: 0, z: 0, w: 1 }
      : { x: 0, y: math.sin(angle * 0.5), z: 0, w: math.cos(angle * 0.5) };

    const sqTick = r.squashTick[slot] ?? 0;
    const sqKind = r.squashKind[slot] ?? 0;
    const isPopping = r.phase === PHASE_POPPING && r.popFlags[slot] === 1;
    const isInteractive =
      r.phase === PHASE_IDLE &&
      (r.selected === slot || (r.selected === NONE && (slot === r.hintA || slot === r.hintB)));
    const squashActive = sqTick > 0 && r.animTick < sqTick + SQUASH_TICKS && !isPopping && !isInteractive;

    let gemEntity: Entity | null = null;
    if (kind === EMPTY || kind >= GEM_COUNT) {
      if (curGem) {
        og.tween.cancelEntity(world, curGem.entity);
        must(world.despawn(curGem.entity));
      }
    } else if (!curGem || curGem.kind !== kind) {
      if (curGem) {
        og.tween.cancelEntity(world, curGem.entity);
        must(world.despawn(curGem.entity));
      }
      const asset = must(og.load.prefab(world, specs[kind]!.prefab));
      gemEntity = must(world.instantiate(asset, {
        position: pos,
        quaternion: quat,
        scale: { x: scale, y: scale, z: scale },
      }));
      must(world.insert(gemEntity, BoardVisual, { layer: LAYER_GEM, slot, kind }));
    } else {
      gemEntity = curGem.entity;
      if (isPopping) og.tween.cancelEntity(world, gemEntity);
      if (squashActive) {
        must(world.set(gemEntity, og.Transform, { position: pos, quaternion: quat }));
      } else {
        must(world.set(gemEntity, og.Transform, {
          position: pos,
          quaternion: quat,
          scale: { x: scale, y: scale, z: scale },
        }));
      }
    }

    if (gemEntity !== null && sqTick === r.animTick && !isPopping) {
      const strong = sqKind >= 2;
      og.tween.squash(world, {
        entity: gemEntity,
        impact: strong
          ? { x: 1.32, y: 0.76, z: 1.32 }
          : { x: 1.18, y: 0.86, z: 1.18 },
        rest: { x: 1, y: 1, z: 1 },
        duration: strong ? 0.22 : 0.16,
      });
    }

    // Distinct visual halo/ring/crown per special gem type (Line-Clear, 3x3 Bomb, Prismatic Color-Bomb).
    const curSp = existingSpecials.get(slot);
    if (sp === SPECIAL_NONE || kind === EMPTY) {
      if (curSp) must(world.despawn(curSp.entity));
    } else {
      const haloAngle =
        sp === SPECIAL_COL
          ? Math.PI * 0.5
          : sp === SPECIAL_BOMB
            ? r.animTick * 0.045
            : sp === SPECIAL_COLOR
              ? r.animTick * 0.075
              : 0;
      const haloQuat = IS_2D
        ? { x: 0, y: 0, z: math.sin(haloAngle * 0.5), w: math.cos(haloAngle * 0.5) }
        : { x: 0, y: math.sin(haloAngle * 0.5), z: 0, w: math.cos(haloAngle * 0.5) };
      const pulseAmp = sp === SPECIAL_COLOR ? 0.10 : sp === SPECIAL_BOMB ? 0.08 : 0.06;
      const baseScale = sp === SPECIAL_COLOR ? 1.08 : sp === SPECIAL_BOMB ? 1.05 : 1.02;
      const haloScale = scale * (baseScale + pulseAmp * math.sin(r.animTick * 0.16));

      if (!curSp || curSp.kind !== sp) {
        if (curSp) must(world.despawn(curSp.entity));
        const asset = must(og.load.prefab(world, specialPrefabId(sp)));
        const e = must(world.instantiate(asset, {
          position: pos,
          quaternion: haloQuat,
          scale: { x: haloScale, y: haloScale, z: haloScale },
        }));
        must(world.insert(e, BoardVisual, { layer: LAYER_SPECIAL, slot, kind: sp }));
      } else {
        must(world.set(curSp.entity, og.Transform, {
          position: pos,
          quaternion: haloQuat,
          scale: { x: haloScale, y: haloScale, z: haloScale },
        }));
      }
    }

    // Frosted / ice tile overlays underneath active icy slots.
    const iced = (r.ice[slot] ?? 0) > 0;
    const curIce = existingIce.get(slot);
    if (!iced) {
      if (curIce !== undefined) must(world.despawn(curIce));
    } else if (curIce === undefined) {
      const asset = must(og.load.prefab(world, "base/kit/ice-tile"));
      const e = must(world.instantiate(asset, {
        position: tileWorldPos(cellRow(slot), cellCol(slot)),
      }));
      must(world.insert(e, BoardVisual, { layer: LAYER_ICE, slot, kind: 1 }));
    }
  }
});

export const kit = {
  resources: [Run, GemCatalog],
  systems: [KitFraming, Play, SyncGems],
  commands: {},
  start(world: World) {
    must(og.table.load(world, "base/kit/tables/gems", GemRow));
    const baseScores: number[] = [];
    const specialKinds: number[] = [];
    const specialBonuses: number[] = [];
    const colorR: number[] = [];
    const colorG: number[] = [];
    const colorB: number[] = [];
    for (const id of GEM_IDS) {
      const row = must(og.table.row(world, "base/kit/tables/gems", id));
      const data = must(og.table.get(world, row, GemRow));
      baseScores.push(data.baseScore);
      specialKinds.push(specialKindFromName(data.specialKind));
      specialBonuses.push(data.specialBonus);
      colorR.push(data.colorR);
      colorG.push(data.colorG);
      colorB.push(data.colorB);
    }
    const cat = must(world.resource(GemCatalog));
    cat.baseScores = baseScores;
    cat.specialKinds = specialKinds;
    cat.specialBonuses = specialBonuses;
    cat.colorR = colorR;
    cat.colorG = colorG;
    cat.colorB = colorB;

    must(og.input.defineAction(world, {
      name: "kit.up",
      label: "Cursor Up",
      bindings: [{ control: "KeyW" }, { control: "ArrowUp" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.down",
      label: "Cursor Down",
      bindings: [{ control: "KeyS" }, { control: "ArrowDown" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.left",
      label: "Cursor Left",
      bindings: [{ control: "KeyA" }, { control: "ArrowLeft" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.right",
      label: "Cursor Right",
      bindings: [{ control: "KeyD" }, { control: "ArrowRight" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.select",
      label: "Select / Swap",
      bindings: [{ control: "Space" }, { control: "Enter" }, { control: "pad.a" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.cancel",
      label: "Cancel Select",
      bindings: [{ control: "KeyQ" }, { control: "Backspace" }, { control: "pad.b" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.boosterHammer",
      label: "Hammer Booster",
      bindings: [{ control: "Digit1" }, { control: "pad.x" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.boosterShuffle",
      label: "Shuffle Booster",
      bindings: [{ control: "Digit2" }, { control: "pad.y" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.padMove",
      label: "Gamepad Cursor",
      kind: "axis2",
      bindings: [{ control: "pad.dpad" }, { control: "pad.leftXY" }],
    }));

    const camera = must(world.resource(og.Camera));
    if (kitView === "top-down-2d") {
      camera.orthographic = true;
      camera.height = 13.0;
      camera.position = { x: 0, y: 0.1, z: 20 };
      camera.lookAt({ x: 0, y: 0.1, z: 0 });
      camera.background = { r: 0.05, g: 0.07, b: 0.11 };
    } else if (kitView === "isometric-2.5d") {
      camera.orthographic = false;
      camera.fov = 34;
      camera.position = { x: 4.5, y: 15.2, z: 12.0 };
      camera.lookAt({ x: 0, y: 0.0, z: 0.25 });
      camera.background = { r: 0.055, g: 0.075, b: 0.12 };
    } else {
      camera.orthographic = false;
      camera.fov = 43;
      camera.position = { x: 0, y: 9.8, z: 11.4 };
      camera.lookAt({ x: 0, y: -0.1, z: 0.35 });
      camera.background = { r: 0.05, g: 0.07, b: 0.115 };
    }

    const rng = must(world.resource(og.Rng));
    const initialCells = generateInitialBoard(rng);
    const initialSpecials = new Array<number>(BOARD_CELLS).fill(SPECIAL_NONE);
    const initialIce = generateInitialIce();
    const initialPops = new Array<number>(BOARD_CELLS).fill(0);
    const initialFall = new Array<number>(BOARD_CELLS).fill(0);
    const initialSquash = new Array<number>(BOARD_CELLS).fill(0);

    const r = must(world.resource(Run));
    r.cells = initialCells;
    r.specials = initialSpecials;
    r.ice = initialIce;
    r.popFlags = initialPops;
    r.fallFrom = initialFall;
    r.squashTick = initialSquash;
    r.squashKind = [...initialSquash];
    r.cursorRow = 2;
    r.cursorCol = 2;
    r.selected = NONE;
    r.swapA = NONE;
    r.swapB = NONE;
    r.phase = PHASE_IDLE;
    r.phaseTick = 0;
    r.score = 0;
    r.movesLeft = INITIAL_MOVES;
    r.movesUsed = 0;
    r.iceLeft = countIce(initialIce);
    r.iceCracked = 0;
    r.idleTicks = 0;
    r.hintA = NONE;
    r.hintB = NONE;
    r.hintsShown = 0;
    r.hammerCount = 1;
    r.shuffleCount = 1;
    r.armedBooster = BOOSTER_NONE;
    r.boostersUsed = 0;
    r.dragStartCell = NONE;
    r.dragPointerId = NONE;
    r.ended = 0;

    const specs = specsFromCatalog(must(world.resource(GemCatalog)));
    const iceAsset = must(og.load.prefab(world, "base/kit/ice-tile"));
    for (let slot = 0; slot < BOARD_CELLS; slot++) {
      const kind = initialCells[slot]!;
      const p = cellWorldPos(cellRow(slot), cellCol(slot));
      const asset = must(og.load.prefab(world, specs[kind]!.prefab));
      const e = must(world.instantiate(asset, { position: p }));
      must(world.insert(e, BoardVisual, { layer: LAYER_GEM, slot, kind }));

      if (initialIce[slot]! > 0) {
        const ie = must(world.instantiate(iceAsset, {
          position: tileWorldPos(cellRow(slot), cellCol(slot)),
        }));
        must(world.insert(ie, BoardVisual, { layer: LAYER_ICE, slot, kind: 1 }));
      }
    }

    const cursorEntity = world.find("kit-cursor");
    if (cursorEntity !== null) {
      must(world.set(cursorEntity, og.Transform, { position: tileWorldPos(2, 2) }));
    }

    puzzleHud(world);
    puzzleFxHud(world);
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const fx = og.ui.scope(world, "kit").get(puzzleFxHud(world));
    return {
      score: r.score,
      bestScore: r.bestScore,
      movesLeft: r.movesLeft,
      movesUsed: r.movesUsed,
      iceLeft: r.iceLeft,
      iceTotal: INITIAL_ICE_SLOTS.length,
      iceCracked: r.iceCracked,
      combo: r.combo,
      maxCombo: r.maxCombo,
      matchesMade: r.matchesMade,
      gemsCleared: r.gemsCleared,
      cascades: r.cascades,
      specialsCreated: r.specialsCreated,
      specialsTriggered: r.specialsTriggered,
      invalidSwaps: r.invalidSwaps,
      shuffles: r.shuffles,
      idleTicks: r.idleTicks,
      hintsShown: r.hintsShown,
      hintA: r.hintA,
      hintB: r.hintB,
      hammerCount: r.hammerCount,
      shuffleCount: r.shuffleCount,
      armedBooster: r.armedBooster,
      boostersUsed: r.boostersUsed,
      activeHits: fx.hits.length,
      cursorRow: r.cursorRow,
      cursorCol: r.cursorCol,
      selected: r.selected,
      phase: r.phase,
      ended: r.ended,
    };
  },
};
