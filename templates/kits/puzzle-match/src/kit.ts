import {
  og,
  math,
  defineComponent,
  defineResource,
  defineSystem,
  f32,
  list,
  u32,
  type Entity,
  type World,
} from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { must, clamp, sound } from "./kit-support.ts";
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
  INITIAL_MOVES,
  NONE,
  SPECIAL_COL,
  SPECIAL_CROSS,
  SPECIAL_NONE,
  TARGET_SCORE,
  applyGravityAndRefill,
  areAdjacent,
  cellCol,
  cellIndex,
  cellRow,
  generateInitialBoard,
  hasValidMove,
  resolveMatches,
  shuffleBoard,
  specialKindFromName,
  wouldSwapMatch,
  type GemSpec,
} from "./board.ts";
import { puzzleHud } from "./hud-state.ts";

export { GemRow } from "./schema/gems.ts";

const IS_2D = kitForm === "2d";

const PHASE_IDLE = 0;
const PHASE_SWAPPING = 1;
const PHASE_BOUNCE_BACK = 2;
const PHASE_POPPING = 3;
const PHASE_FALLING = 4;

const SWAP_TICKS = 10;
const BOUNCE_TICKS = 10;
const POP_TICKS = 10;
const FALL_TICKS = 12;
const COMBO_DISPLAY_TICKS = 120;
const SHUFFLE_BANNER_TICKS = 75;

const GEM_Y_3D = 0.48;

const GemVisual = defineComponent("PuzzleGemVisual", {
  slot: u32(0),
  kind: u32(0),
});

const Run = defineResource("PuzzleRun", {
  cells: list(u32(), BOARD_CELLS),
  specials: list(u32(), BOARD_CELLS),
  popFlags: list(u32(), BOARD_CELLS),
  fallFrom: list(f32(), BOARD_CELLS),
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
  movesLeft: u32(INITIAL_MOVES),
  movesUsed: u32(0),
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
  ended: u32(0),
  hitSeq: u32(0),
  animTick: u32(0),
  dragStartCell: u32(NONE),
  padAxisLatched: u32(0),
});

function loadGemSpecs(world: World): GemSpec[] {
  const specs: GemSpec[] = [];
  for (const id of GEM_IDS) {
    const row = must(og.table.row(world, "base/kit/tables/gems", id));
    const data = must(og.table.get(world, row, GemRow));
    specs.push({
      id,
      nameKey: data.nameKey,
      prefab: data.prefab,
      shape: data.shape,
      baseScore: data.baseScore,
      specialKind: specialKindFromName(data.specialKind),
      specialBonus: data.specialBonus,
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

function startSwap(
  r: { phase: number; phaseTick: number; swapA: number; swapB: number; selected: number; dragStartCell: number },
  a: number,
  b: number,
) {
  r.swapA = a;
  r.swapB = b;
  r.selected = NONE;
  r.dragStartCell = NONE;
  r.phase = PHASE_SWAPPING;
  r.phaseTick = 0;
}

function computeGrade(score: number, movesLeft: number): string {
  if (score >= TARGET_SCORE + 500 || movesLeft >= 2) return "S";
  if (score >= TARGET_SCORE + 200 || movesLeft >= 1) return "A";
  return "B";
}

function computeSlotPose(
  r: {
    phase: number;
    phaseTick: number;
    swapA: number;
    swapB: number;
    selected: number;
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
      ? 1 + popProgress * 0.6
      : Math.max(0.02, 1.18 * (1 - (popProgress - 0.3) / 0.7));
    lift = popProgress * 0.25;
  } else if (r.phase === PHASE_FALLING) {
    const fromRow = r.fallFrom[slot] ?? row;
    if (fromRow !== row) {
      row = fromRow + (row - fromRow) * fallProgress;
    }
  }

  const isSelected = r.phase === PHASE_IDLE && r.selected === slot;
  if (isSelected) {
    const pulse = 0.5 + 0.5 * math.sin(r.animTick * 0.14);
    lift += IS_2D ? 0 : 0.22 + 0.06 * pulse;
    scale *= 1.12 + 0.04 * pulse;
  } else if (!IS_2D && r.phase === PHASE_IDLE) {
    lift += 0.03 * math.sin(r.animTick * 0.05 + slot * 0.45);
  }

  return { pos: cellWorldPos(row, col, lift), scale };
}

const Play = defineSystem("KitPuzzlePlay", {
  state: "session",
  value: "playing",
  reads: [og.Input, og.Pointers, og.PointerDown, og.PointerUp, og.Camera],
  writes: [Run, ShellAction, og.Transform, og.Rng],
}, (_q, _time, world) => {
  const r = must(world.resource(Run));
  if (r.ended) return;

  r.animTick++;
  if (r.comboDisplayTicks > 0) {
    r.comboDisplayTicks--;
    if (r.comboDisplayTicks === 0) r.combo = 0;
  }
  if (r.shuffleBannerTicks > 0) r.shuffleBannerTicks--;

  const specs = loadGemSpecs(world);
  const hits: DamageHit[] = [];

  const triggerResolution = (useSwapPivot: boolean): boolean => {
    const cells = [...r.cells];
    const specials = [...r.specials];
    const nextStep = r.cascadeStep + 1;
    const res = resolveMatches(
      cells,
      specials,
      specs,
      nextStep,
      useSwapPivot ? r.swapA : NONE,
      useSwapPivot ? r.swapB : NONE,
    );
    if (res.clearedCount === 0) return false;

    r.cascadeStep = nextStep;
    r.combo = nextStep;
    if (r.combo > r.maxCombo) r.maxCombo = r.combo;
    r.comboDisplayTicks = COMBO_DISPLAY_TICKS;
    r.matchesMade++;
    r.gemsCleared += res.clearedCount;
    r.score += res.totalScore;
    if (r.score > r.bestScore) r.bestScore = r.score;
    if (nextStep >= 2) {
      r.cascades++;
      og.assert.reachable("puzzle cascade matched");
    }

    const popFlags = new Array<number>(BOARD_CELLS).fill(0);
    for (let i = 0; i < BOARD_CELLS; i++) {
      if (res.cleared[i]) popFlags[i] = 1;
    }

    for (const sp of res.spawnedSpecials) {
      popFlags[sp.idx] = 0;
      specials[sp.idx] = sp.special;
      r.specialsCreated++;
      og.assert.reachable("puzzle special created");
    }
    if (res.triggeredSpecials.length > 0) {
      r.specialsTriggered += res.triggeredSpecials.length;
      og.assert.reachable("puzzle special triggered");
    }

    r.specials = specials;
    r.popFlags = popFlags;
    r.phase = PHASE_POPPING;
    r.phaseTick = 0;

    sound(world);
    const shakeTrauma = Math.min(
      0.48,
      0.10 + 0.08 * nextStep + (res.triggeredSpecials.length > 0 ? 0.16 : 0),
    );
    og.camera.shake(world, shakeTrauma);

    r.hitSeq++;
    const fp = cellWorldPos(cellRow(res.focusIdx), cellCol(res.focusIdx), IS_2D ? 0.2 : 0.75);
    hits.push({
      id: `score-${r.hitSeq}`,
      entity: 0,
      at: `${fp.x.toFixed(2)} ${(fp.y + (IS_2D ? 0.35 : 0.25)).toFixed(2)} ${fp.z.toFixed(2)}`,
      amount: res.totalScore,
      kind: nextStep >= 2 || res.triggeredSpecials.length > 0 ? "crit" : "heal",
    });

    return true;
  };

  if (r.phase === PHASE_IDLE) {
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
      if (r.selected !== NONE) {
        const sr = cellRow(r.selected);
        const sc = cellCol(r.selected);
        const nr = sr + dirR;
        const nc = sc + dirC;
        if (nr >= 0 && nr < BOARD_SIZE && nc >= 0 && nc < BOARD_SIZE) {
          const target = cellIndex(nr, nc);
          r.cursorRow = nr;
          r.cursorCol = nc;
          startSwap(r, r.selected, target);
        }
      } else {
        r.cursorRow = clamp(r.cursorRow + dirR, 0, BOARD_SIZE - 1);
        r.cursorCol = clamp(r.cursorCol + dirC, 0, BOARD_SIZE - 1);
      }
    } else if (og.input.isActionJustPressed(world, "kit.cancel")) {
      r.selected = NONE;
    } else if (og.input.isActionJustPressed(world, "kit.select")) {
      const cur = cellIndex(r.cursorRow, r.cursorCol);
      if (r.selected === NONE) {
        r.selected = cur;
      } else if (r.selected === cur) {
        r.selected = NONE;
      } else if (areAdjacent(r.selected, cur)) {
        startSwap(r, r.selected, cur);
      } else {
        r.selected = cur;
      }
    }

    if (r.phase === PHASE_IDLE) {
      for (const ev of world.events(og.PointerDown)) {
        if (ev.button !== "left" && ev.button !== "none") continue;
        const hit = raycastCell(world, ev.x, ev.y);
        if (hit === NONE) {
          r.selected = NONE;
          r.dragStartCell = NONE;
          continue;
        }
        r.cursorRow = cellRow(hit);
        r.cursorCol = cellCol(hit);
        r.dragStartCell = hit;
        if (r.selected === NONE) {
          r.selected = hit;
        } else if (r.selected === hit) {
          r.selected = NONE;
        } else if (areAdjacent(r.selected, hit)) {
          startSwap(r, r.selected, hit);
        } else {
          r.selected = hit;
        }
        break;
      }
      for (const _ev of world.events(og.PointerUp)) {
        r.dragStartCell = NONE;
      }
      if (r.phase === PHASE_IDLE && r.dragStartCell !== NONE) {
        const ptrs = must(world.resource(og.Pointers));
        if (ptrs.down(0)) {
          const pos = ptrs.position(0);
          const dragHit = raycastCell(world, pos.x, pos.y);
          if (dragHit !== NONE && areAdjacent(r.dragStartCell, dragHit)) {
            r.cursorRow = cellRow(dragHit);
            r.cursorCol = cellCol(dragHit);
            startSwap(r, r.dragStartCell, dragHit);
          }
        } else {
          r.dragStartCell = NONE;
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
        og.assert.reachable("puzzle valid swap");
        triggerResolution(true);
      } else {
        r.invalidSwaps++;
        r.phase = PHASE_BOUNCE_BACK;
        r.phaseTick = 0;
        og.camera.shake(world, 0.08);
        og.assert.reachable("puzzle invalid swap rejected");
      }
    }
  } else if (r.phase === PHASE_BOUNCE_BACK) {
    r.phaseTick++;
    if (r.phaseTick >= BOUNCE_TICKS) {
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
      if (!triggerResolution(false)) {
        if (r.score >= TARGET_SCORE) {
          r.ended = 1;
          r.phase = PHASE_IDLE;
          og.assert.reachable("puzzle goal reached");
          finishKitRun(world, {
            won: true,
            title: "kit.puzzle.victory",
            grade: computeGrade(r.score, r.movesLeft),
            score: r.score,
            best: Math.max(r.bestScore, r.score),
            stats: [
              { id: "score", name: "kit.puzzle.stat.score", value: r.score, best: true },
              { id: "movesLeft", name: "kit.puzzle.stat.movesLeft", value: r.movesLeft, best: false },
              { id: "bestCombo", name: "kit.puzzle.stat.bestCombo", value: r.maxCombo, best: false },
              { id: "gemsCleared", name: "kit.puzzle.stat.gemsCleared", value: r.gemsCleared, best: false },
              { id: "specials", name: "kit.puzzle.stat.specials", value: r.specialsTriggered, best: false },
            ],
          });
        } else if (r.movesLeft === 0) {
          r.ended = 2;
          r.phase = PHASE_IDLE;
          og.assert.reachable("puzzle out of moves");
          finishKitRun(world, {
            won: false,
            title: "kit.puzzle.defeat",
            grade: "C",
            score: r.score,
            best: Math.max(r.bestScore, r.score),
            stats: [
              { id: "score", name: "kit.puzzle.stat.score", value: r.score, best: false },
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
            og.assert.reachable("puzzle board shuffled");
          }
          r.phase = PHASE_IDLE;
          r.phaseTick = 0;
        }
      }
    }
  }

  // Update cursor & selection ring indicators.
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

  // Update special line-clear halo indicators (lazily spawned, hidden off-board when inactive).
  for (let slot = 0; slot < BOARD_CELLS; slot++) {
    const haloName = `special-halo-${slot}`;
    const sp = r.specials[slot]!;
    const active = sp !== SPECIAL_NONE && r.cells[slot] !== EMPTY;
    const existingHalo = world.find(haloName);
    if (!active) {
      if (existingHalo !== null) {
        must(world.set(existingHalo, og.Transform, {
          position: { x: 0, y: -30, z: 0 },
          scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
        }));
      }
      continue;
    }
    const { pos, scale } = computeSlotPose(r, slot);
    const haloAngle =
      sp === SPECIAL_COL
        ? Math.PI * 0.5
        : sp === SPECIAL_CROSS
          ? r.animTick * 0.06
          : 0;
    const haloQuat = IS_2D
      ? { x: 0, y: 0, z: math.sin(haloAngle * 0.5), w: math.cos(haloAngle * 0.5) }
      : { x: 0, y: math.sin(haloAngle * 0.5), z: 0, w: math.cos(haloAngle * 0.5) };
    const haloScale = scale * (1.02 + 0.06 * math.sin(r.animTick * 0.16));
    if (existingHalo === null) {
      const asset = must(og.load.prefab(world, "base/kit/special-halo"));
      must(world.instantiate(asset, {
        name: haloName,
        position: pos,
        quaternion: haloQuat,
        scale: { x: haloScale, y: haloScale, z: haloScale },
      }));
    } else {
      must(world.set(existingHalo, og.Transform, {
        position: pos,
        quaternion: haloQuat,
        scale: { x: haloScale, y: haloScale, z: haloScale },
      }));
    }
  }

  const comboActive = r.combo >= 1 && r.comboDisplayTicks > 0;
  must(puzzleHud(world).set({
    score: r.score,
    target: TARGET_SCORE,
    progress: clamp(r.score / TARGET_SCORE, 0, 1),
    movesLeft: r.movesLeft,
    movesMax: INITIAL_MOVES,
    comboCount: comboActive ? r.combo : 0,
    comboMultiplier: comboActive ? r.combo : 1,
    comboRemaining: comboActive ? r.comboDisplayTicks / COMBO_DISPLAY_TICKS : -1,
    comboState: comboActive ? "active" : "idle",
    shuffled: r.shuffleBannerTicks > 0,
    hits,
  }));
});

const SyncGems = defineSystem("KitPuzzleSyncGems", {
  state: "session",
  value: "playing",
  after: ["KitPuzzlePlay"],
  reads: [Run],
  writes: [GemVisual, og.Transform],
}, (q, _time, world) => {
  const r = must(world.resource(Run));
  const specs = loadGemSpecs(world);
  const existing = new Map<number, { entity: Entity; kind: number }>();

  for (const arch of q.archetypes()) {
    const col = arch.column(GemVisual);
    for (let i = 0; i < arch.count; i++) {
      const e = arch.entity(i) as Entity;
      const slot = col.slot[i]!;
      const kind = col.kind[i]!;
      existing.set(slot, { entity: e, kind });
    }
  }

  for (let slot = 0; slot < BOARD_CELLS; slot++) {
    const kind = r.cells[slot]!;
    const cur = existing.get(slot);
    const { pos, scale } = computeSlotPose(r, slot);
    const angle = IS_2D ? 0 : r.animTick * 0.015 + slot * 0.35;
    const quat = IS_2D
      ? { x: 0, y: 0, z: 0, w: 1 }
      : { x: 0, y: math.sin(angle * 0.5), z: 0, w: math.cos(angle * 0.5) };

    if (kind === EMPTY || kind >= GEM_COUNT) {
      if (cur) must(world.despawn(cur.entity));
    } else if (!cur || cur.kind !== kind) {
      if (cur) must(world.despawn(cur.entity));
      const asset = must(og.load.prefab(world, specs[kind]!.prefab));
      const e = must(world.instantiate(asset, {
        position: pos,
        quaternion: quat,
        scale: { x: scale, y: scale, z: scale },
      }));
      must(world.insert(e, GemVisual, { slot, kind }));
    } else {
      must(world.set(cur.entity, og.Transform, {
        position: pos,
        quaternion: quat,
        scale: { x: scale, y: scale, z: scale },
      }));
    }
  }
});

export const kit = {
  resources: [Run],
  systems: [KitFraming, Play, SyncGems],
  commands: {},
  start(world: World) {
    must(og.table.load(world, "base/kit/tables/gems", GemRow));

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
      name: "kit.padMove",
      label: "Gamepad Cursor",
      kind: "axis2",
      bindings: [{ control: "pad.dpad" }, { control: "pad.leftXY" }],
    }));

    const camera = must(world.resource(og.Camera));
    if (kitView === "top-down-2d") {
      camera.orthographic = true;
      camera.height = 11.4;
      camera.position = { x: 0, y: 0.2, z: 20 };
      camera.lookAt({ x: 0, y: 0.2, z: 0 });
      camera.background = { r: 0.05, g: 0.07, b: 0.11 };
    } else if (kitView === "isometric-2.5d") {
      camera.orthographic = false;
      camera.fov = 31;
      camera.position = { x: 4.2, y: 14.2, z: 11.2 };
      camera.lookAt({ x: 0, y: 0.0, z: 0.25 });
      camera.background = { r: 0.055, g: 0.075, b: 0.12 };
    } else {
      camera.orthographic = false;
      camera.fov = 40;
      camera.position = { x: 0, y: 9.0, z: 10.6 };
      camera.lookAt({ x: 0, y: -0.1, z: 0.35 });
      camera.background = { r: 0.05, g: 0.07, b: 0.115 };
    }

    const rng = must(world.resource(og.Rng));
    const initialCells = generateInitialBoard(rng);
    const initialSpecials = new Array<number>(BOARD_CELLS).fill(SPECIAL_NONE);
    const initialPops = new Array<number>(BOARD_CELLS).fill(0);
    const initialFall = new Array<number>(BOARD_CELLS).fill(0);

    const r = must(world.resource(Run));
    r.cells = initialCells;
    r.specials = initialSpecials;
    r.popFlags = initialPops;
    r.fallFrom = initialFall;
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
    r.ended = 0;

    const specs = loadGemSpecs(world);
    for (let slot = 0; slot < BOARD_CELLS; slot++) {
      const kind = initialCells[slot]!;
      const p = cellWorldPos(cellRow(slot), cellCol(slot));
      const asset = must(og.load.prefab(world, specs[kind]!.prefab));
      const e = must(world.instantiate(asset, { position: p }));
      must(world.insert(e, GemVisual, { slot, kind }));
    }

    const cursorEntity = world.find("kit-cursor");
    if (cursorEntity !== null) {
      must(world.set(cursorEntity, og.Transform, { position: tileWorldPos(2, 2) }));
    }

    puzzleHud(world);
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    return {
      score: r.score,
      movesLeft: r.movesLeft,
      movesUsed: r.movesUsed,
      combo: r.combo,
      maxCombo: r.maxCombo,
      matchesMade: r.matchesMade,
      gemsCleared: r.gemsCleared,
      cascades: r.cascades,
      specialsCreated: r.specialsCreated,
      specialsTriggered: r.specialsTriggered,
      invalidSwaps: r.invalidSwaps,
      shuffles: r.shuffles,
      cursorRow: r.cursorRow,
      cursorCol: r.cursorCol,
      selected: r.selected,
      phase: r.phase,
      ended: r.ended,
    };
  },
};
