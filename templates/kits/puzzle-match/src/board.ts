export const BOARD_SIZE = 6;
export const BOARD_CELLS = BOARD_SIZE * BOARD_SIZE;
export const CELL_SIZE = 1.18;
export const GEM_IDS = ["ruby", "sapphire", "emerald", "amber", "amethyst"] as const;
export const GEM_COUNT = GEM_IDS.length;

export const EMPTY = 99;
export const NONE = 99;

export const SPECIAL_NONE = 0;
export const SPECIAL_ROW = 1;
export const SPECIAL_COL = 2;
export const SPECIAL_BOMB = 3;
export const SPECIAL_COLOR = 4;

export const INITIAL_MOVES = 10;
export const TARGET_SCORE = 2000;
export const STAR_MAX_SCORE = 3200;

/** Central 2x2 frosted tiles that must be cracked alongside reaching TARGET_SCORE. */
export const INITIAL_ICE_SLOTS = [14, 15, 20, 21] as const;
export const ICE_CRACK_BONUS = 120;

export interface RngLike {
  integer(low: number, high: number): number;
}

export interface GemSpec {
  readonly id: string;
  readonly nameKey: string;
  readonly prefab: string;
  readonly shape: string;
  readonly baseScore: number;
  readonly specialKind: number;
  readonly specialBonus: number;
  readonly colorR: number;
  readonly colorG: number;
  readonly colorB: number;
}

export function specialKindFromName(name: string): number {
  if (name === "row") return SPECIAL_ROW;
  if (name === "col") return SPECIAL_COL;
  if (name === "bomb") return SPECIAL_BOMB;
  if (name === "color") return SPECIAL_COLOR;
  return SPECIAL_NONE;
}

export function cellIndex(row: number, col: number): number {
  return row * BOARD_SIZE + col;
}

export function cellRow(idx: number): number {
  return Math.floor(idx / BOARD_SIZE);
}

export function cellCol(idx: number): number {
  return idx % BOARD_SIZE;
}

export function areAdjacent(a: number, b: number): boolean {
  if (a < 0 || a >= BOARD_CELLS || b < 0 || b >= BOARD_CELLS) return false;
  const dr = Math.abs(cellRow(a) - cellRow(b));
  const dc = Math.abs(cellCol(a) - cellCol(b));
  return dr + dc === 1;
}

export function generateInitialIce(): number[] {
  const ice = new Array<number>(BOARD_CELLS).fill(0);
  for (const idx of INITIAL_ICE_SLOTS) {
    if (idx >= 0 && idx < BOARD_CELLS) ice[idx] = 1;
  }
  return ice;
}

export function countIce(ice: readonly number[]): number {
  let n = 0;
  for (let i = 0; i < ice.length; i++) {
    if ((ice[i] ?? 0) > 0) n++;
  }
  return n;
}

export function hasMatchAt(cells: readonly number[]): boolean {
  for (let r = 0; r < BOARD_SIZE; r++) {
    for (let c = 0; c <= BOARD_SIZE - 3; c++) {
      const k = cells[cellIndex(r, c)]!;
      if (k !== EMPTY && k === cells[cellIndex(r, c + 1)] && k === cells[cellIndex(r, c + 2)]) {
        return true;
      }
    }
  }
  for (let c = 0; c < BOARD_SIZE; c++) {
    for (let r = 0; r <= BOARD_SIZE - 3; r++) {
      const k = cells[cellIndex(r, c)]!;
      if (k !== EMPTY && k === cells[cellIndex(r + 1, c)] && k === cells[cellIndex(r + 2, c)]) {
        return true;
      }
    }
  }
  return false;
}

export function wouldSwapMatch(
  cells: readonly number[],
  specials: readonly number[],
  a: number,
  b: number,
): boolean {
  if (!areAdjacent(a, b)) return false;
  if (cells[a] === EMPTY || cells[b] === EMPTY) return false;
  // Prismatic Color-Bomb can swap with ANY adjacent gem.
  if (specials[a] === SPECIAL_COLOR || specials[b] === SPECIAL_COLOR) return true;
  // Two specials swapped together always detonate as a combo.
  if (specials[a]! > SPECIAL_NONE && specials[b]! > SPECIAL_NONE) return true;
  if (cells[a] === cells[b]) return false;
  const copy = [...cells];
  const tmp = copy[a]!;
  copy[a] = copy[b]!;
  copy[b] = tmp;
  return hasMatchAt(copy);
}

export function findValidSwap(cells: readonly number[], specials: readonly number[]): [number, number] | null {
  for (let r = 0; r < BOARD_SIZE; r++) {
    for (let c = 0; c < BOARD_SIZE; c++) {
      const i = cellIndex(r, c);
      if (c + 1 < BOARD_SIZE) {
        const right = cellIndex(r, c + 1);
        if (wouldSwapMatch(cells, specials, i, right)) return [i, right];
      }
      if (r + 1 < BOARD_SIZE) {
        const down = cellIndex(r + 1, c);
        if (wouldSwapMatch(cells, specials, i, down)) return [i, down];
      }
    }
  }
  return null;
}

export function hasValidMove(cells: readonly number[], specials: readonly number[]): boolean {
  return findValidSwap(cells, specials) !== null;
}

/** Generate a deterministic 6x6 board with no initial 3-in-a-row and at least one valid swap. */
export function generateInitialBoard(rng: RngLike): number[] {
  const specials = new Array<number>(BOARD_CELLS).fill(SPECIAL_NONE);
  for (let attempt = 0; attempt < 24; attempt++) {
    const cells = new Array<number>(BOARD_CELLS).fill(EMPTY);
    for (let r = 0; r < BOARD_SIZE; r++) {
      for (let c = 0; c < BOARD_SIZE; c++) {
        let kind = rng.integer(0, GEM_COUNT - 1);
        for (let tries = 0; tries < GEM_COUNT; tries++) {
          const leftMatch =
            c >= 2 &&
            cells[cellIndex(r, c - 1)] === kind &&
            cells[cellIndex(r, c - 2)] === kind;
          const upMatch =
            r >= 2 &&
            cells[cellIndex(r - 1, c)] === kind &&
            cells[cellIndex(r - 2, c)] === kind;
          if (!leftMatch && !upMatch) break;
          kind = (kind + 1) % GEM_COUNT;
        }
        cells[cellIndex(r, c)] = kind;
      }
    }
    if (hasValidMove(cells, specials)) return cells;
  }
  // Fallback deterministic board with guaranteed valid moves.
  const fallback = new Array<number>(BOARD_CELLS).fill(0);
  for (let r = 0; r < BOARD_SIZE; r++) {
    for (let c = 0; c < BOARD_SIZE; c++) {
      fallback[cellIndex(r, c)] = (r * 2 + c) % GEM_COUNT;
    }
  }
  fallback[cellIndex(2, 2)] = fallback[cellIndex(2, 0)]!;
  return fallback;
}

/** Deterministically shuffle the board on deadlock using og.Rng (never Math.random). */
export function shuffleBoard(
  cells: number[],
  specials: number[],
  rng: RngLike,
): { cells: number[]; specials: number[] } {
  const nextCells = [...cells];
  const nextSpecials = [...specials];
  for (let attempt = 0; attempt < 24; attempt++) {
    for (let i = BOARD_CELLS - 1; i > 0; i--) {
      const j = rng.integer(0, i);
      const ck = nextCells[i]!;
      nextCells[i] = nextCells[j]!;
      nextCells[j] = ck;
      const cs = nextSpecials[i]!;
      nextSpecials[i] = nextSpecials[j]!;
      nextSpecials[j] = cs;
    }
    if (!hasMatchAt(nextCells) && hasValidMove(nextCells, nextSpecials)) {
      return { cells: nextCells, specials: nextSpecials };
    }
  }
  // Guarantee a playable non-matching board if all random permutations deadlocked.
  const fresh = generateInitialBoard(rng);
  return { cells: fresh, specials: new Array<number>(BOARD_CELLS).fill(SPECIAL_NONE) };
}

export interface MatchResolution {
  readonly cleared: boolean[];
  readonly clearedCount: number;
  readonly spawnedSpecials: { idx: number; kind: number; special: number }[];
  readonly triggeredSpecials: number[];
  readonly triggeredKinds: number[];
  readonly totalScore: number;
  readonly focusIdx: number;
}

function mostAbundantKind(cells: readonly number[]): number {
  const counts = new Array<number>(GEM_COUNT).fill(0);
  for (let i = 0; i < BOARD_CELLS; i++) {
    const k = cells[i]!;
    if (k >= 0 && k < GEM_COUNT) counts[k]!++;
  }
  let bestKind = 0;
  let bestCount = -1;
  for (let k = 0; k < GEM_COUNT; k++) {
    if (counts[k]! > bestCount) {
      bestCount = counts[k]!;
      bestKind = k;
    }
  }
  return bestKind;
}

function runSpecialDetonations(
  cells: readonly number[],
  specials: readonly number[],
  cleared: boolean[],
  detonated: boolean[],
  triggeredSpecials: number[],
  triggeredKinds: number[],
): void {
  let changed = true;
  while (changed) {
    changed = false;
    for (let i = 0; i < BOARD_CELLS; i++) {
      if (!cleared[i] || detonated[i] || specials[i] === SPECIAL_NONE) continue;
      detonated[i] = true;
      const sp = specials[i]!;
      triggeredSpecials.push(i);
      triggeredKinds.push(sp);
      const r = cellRow(i);
      const c = cellCol(i);
      if (sp === SPECIAL_ROW) {
        for (let col = 0; col < BOARD_SIZE; col++) {
          const t = cellIndex(r, col);
          if (!cleared[t] && cells[t] !== EMPTY) {
            cleared[t] = true;
            changed = true;
          }
        }
      } else if (sp === SPECIAL_COL) {
        for (let row = 0; row < BOARD_SIZE; row++) {
          const t = cellIndex(row, c);
          if (!cleared[t] && cells[t] !== EMPTY) {
            cleared[t] = true;
            changed = true;
          }
        }
      } else if (sp === SPECIAL_BOMB) {
        for (let dr = -1; dr <= 1; dr++) {
          for (let dc = -1; dc <= 1; dc++) {
            const nr = r + dr;
            const nc = c + dc;
            if (nr < 0 || nr >= BOARD_SIZE || nc < 0 || nc >= BOARD_SIZE) continue;
            const t = cellIndex(nr, nc);
            if (!cleared[t] && cells[t] !== EMPTY) {
              cleared[t] = true;
              changed = true;
            }
          }
        }
      } else if (sp === SPECIAL_COLOR) {
        const targetKind = cells[i] !== EMPTY && cells[i]! < GEM_COUNT
          ? cells[i]!
          : mostAbundantKind(cells);
        for (let t = 0; t < BOARD_CELLS; t++) {
          if (!cleared[t] && cells[t] === targetKind) {
            cleared[t] = true;
            changed = true;
          }
        }
      }
    }
  }
}

function specialDetonateBonus(sp: number, kind: number, specs: readonly GemSpec[]): number {
  if (sp === SPECIAL_COLOR) return 360;
  if (sp === SPECIAL_BOMB) return 240;
  if (kind >= 0 && kind < specs.length) return specs[kind]!.specialBonus;
  return 160;
}

function specialForgeBonus(sp: number): number {
  if (sp === SPECIAL_COLOR) return 200;
  if (sp === SPECIAL_BOMB) return 140;
  return 90;
}

/**
 * Resolve all horizontal/vertical 3+ matches, shape-based special upgrades
 * (4-in-row -> Line-Clear, L/T -> 3x3 Bomb, 5-in-line -> Prismatic Color-Bomb),
 * direct Color-Bomb / Special-Special swaps, and chained detonations.
 */
export function resolveMatches(
  cells: readonly number[],
  specials: readonly number[],
  specs: readonly GemSpec[],
  comboMultiplier: number,
  swapA: number,
  swapB: number,
): MatchResolution {
  const matched = new Array<boolean>(BOARD_CELLS).fill(false);
  const hRunLen = new Array<number>(BOARD_CELLS).fill(0);
  const vRunLen = new Array<number>(BOARD_CELLS).fill(0);
  const cleared = new Array<boolean>(BOARD_CELLS).fill(false);
  const detonated = new Array<boolean>(BOARD_CELLS).fill(false);
  const triggeredSpecials: number[] = [];
  const triggeredKinds: number[] = [];

  // Direct Color-Bomb swap: clears every gem of the partner's color (or the whole board for double Color-Bomb).
  if (
    swapA !== NONE &&
    swapB !== NONE &&
    areAdjacent(swapA, swapB) &&
    (specials[swapA] === SPECIAL_COLOR || specials[swapB] === SPECIAL_COLOR)
  ) {
    if (specials[swapA] === SPECIAL_COLOR && specials[swapB] === SPECIAL_COLOR) {
      detonated[swapA] = true;
      detonated[swapB] = true;
      triggeredSpecials.push(swapA, swapB);
      triggeredKinds.push(SPECIAL_COLOR, SPECIAL_COLOR);
      for (let i = 0; i < BOARD_CELLS; i++) {
        if (cells[i] !== EMPTY) cleared[i] = true;
      }
    } else {
      const cbIdx = specials[swapA] === SPECIAL_COLOR ? swapA : swapB;
      const otherIdx = cbIdx === swapA ? swapB : swapA;
      const targetKind = cells[otherIdx]!;
      detonated[cbIdx] = true;
      triggeredSpecials.push(cbIdx);
      triggeredKinds.push(SPECIAL_COLOR);
      cleared[cbIdx] = true;
      cleared[otherIdx] = true;
      if (targetKind !== EMPTY) {
        for (let i = 0; i < BOARD_CELLS; i++) {
          if (cells[i] === targetKind) cleared[i] = true;
        }
      }
    }
  } else if (
    swapA !== NONE &&
    swapB !== NONE &&
    areAdjacent(swapA, swapB) &&
    specials[swapA]! > SPECIAL_NONE &&
    specials[swapB]! > SPECIAL_NONE
  ) {
    // Special + Special direct swap combo triggers both immediately.
    cleared[swapA] = true;
    cleared[swapB] = true;
  }

  // Horizontal runs of 3+.
  for (let r = 0; r < BOARD_SIZE; r++) {
    let c = 0;
    while (c < BOARD_SIZE) {
      const k = cells[cellIndex(r, c)]!;
      if (k === EMPTY) {
        c++;
        continue;
      }
      let end = c + 1;
      while (end < BOARD_SIZE && cells[cellIndex(r, end)] === k) end++;
      const runLen = end - c;
      if (runLen >= 3) {
        for (let col = c; col < end; col++) {
          const idx = cellIndex(r, col);
          matched[idx] = true;
          cleared[idx] = true;
          if (runLen > hRunLen[idx]!) hRunLen[idx] = runLen;
        }
      }
      c = end;
    }
  }

  // Vertical runs of 3+.
  for (let c = 0; c < BOARD_SIZE; c++) {
    let r = 0;
    while (r < BOARD_SIZE) {
      const k = cells[cellIndex(r, c)]!;
      if (k === EMPTY) {
        r++;
        continue;
      }
      let end = r + 1;
      while (end < BOARD_SIZE && cells[cellIndex(end, c)] === k) end++;
      const runLen = end - r;
      if (runLen >= 3) {
        for (let row = r; row < end; row++) {
          const idx = cellIndex(row, c);
          matched[idx] = true;
          cleared[idx] = true;
          if (runLen > vRunLen[idx]!) vRunLen[idx] = runLen;
        }
      }
      r = end;
    }
  }

  // Find connected match groups of identical kind to forge shape-based special gems:
  // - Match-5+ in a line -> Prismatic Color-Bomb
  // - L or T intersection -> 3x3 Bomb Gem
  // - Match-4 horizontal -> Row Line-Clear Gem
  // - Match-4 vertical -> Column Line-Clear Gem
  const visited = new Array<boolean>(BOARD_CELLS).fill(false);
  const spawnedSpecials: { idx: number; kind: number; special: number }[] = [];
  for (let i = 0; i < BOARD_CELLS; i++) {
    if (!matched[i] || visited[i]) continue;
    const kind = cells[i]!;
    if (kind === EMPTY) continue;
    const queue = [i];
    const group: number[] = [];
    visited[i] = true;
    while (queue.length > 0) {
      const cur = queue.shift()!;
      group.push(cur);
      const r = cellRow(cur);
      const c = cellCol(cur);
      const neighbors = [
        r > 0 ? cellIndex(r - 1, c) : -1,
        r + 1 < BOARD_SIZE ? cellIndex(r + 1, c) : -1,
        c > 0 ? cellIndex(r, c - 1) : -1,
        c + 1 < BOARD_SIZE ? cellIndex(r, c + 1) : -1,
      ];
      for (const n of neighbors) {
        if (n >= 0 && matched[n] && !visited[n] && cells[n] === kind) {
          visited[n] = true;
          queue.push(n);
        }
      }
    }

    let maxH = 0;
    let maxV = 0;
    let intersectIdx = -1;
    for (const idx of group) {
      const hl = hRunLen[idx]!;
      const vl = vRunLen[idx]!;
      if (hl > maxH) maxH = hl;
      if (vl > maxV) maxV = vl;
      if (hl >= 3 && vl >= 3 && intersectIdx < 0) intersectIdx = idx;
    }

    let forged = SPECIAL_NONE;
    if (maxH >= 5 || maxV >= 5) {
      forged = SPECIAL_COLOR;
    } else if (maxH >= 3 && maxV >= 3) {
      forged = SPECIAL_BOMB;
    } else if (maxH >= 4) {
      forged = SPECIAL_ROW;
    } else if (maxV >= 4) {
      forged = SPECIAL_COL;
    }

    if (forged !== SPECIAL_NONE) {
      let pivot = intersectIdx >= 0 ? intersectIdx : group[Math.floor(group.length / 2)]!;
      if (group.includes(swapB)) pivot = swapB;
      else if (group.includes(swapA)) pivot = swapA;
      if (specials[pivot] === SPECIAL_NONE) {
        spawnedSpecials.push({ idx: pivot, kind, special: forged });
      }
    }
  }

  // Detonate any special gems caught in the cleared cells (with chain reactions).
  runSpecialDetonations(cells, specials, cleared, detonated, triggeredSpecials, triggeredKinds);

  let clearedCount = 0;
  let basePoints = 0;
  let focusIdx = -1;
  for (let i = 0; i < BOARD_CELLS; i++) {
    if (!cleared[i]) continue;
    clearedCount++;
    if (focusIdx < 0) focusIdx = i;
    const k = cells[i]!;
    if (k >= 0 && k < specs.length) {
      basePoints += specs[k]!.baseScore;
    }
  }
  if (swapB !== NONE && cleared[swapB]) focusIdx = swapB;
  else if (swapA !== NONE && cleared[swapA]) focusIdx = swapA;

  let bonusPoints = 0;
  for (const sp of spawnedSpecials) {
    bonusPoints += specialForgeBonus(sp.special);
    if (focusIdx < 0) focusIdx = sp.idx;
  }
  for (let t = 0; t < triggeredSpecials.length; t++) {
    const idx = triggeredSpecials[t]!;
    const spKind = triggeredKinds[t]!;
    bonusPoints += specialDetonateBonus(spKind, cells[idx]!, specs);
  }

  const totalScore = Math.round((basePoints + bonusPoints) * Math.max(1, comboMultiplier));

  return {
    cleared,
    clearedCount,
    spawnedSpecials,
    triggeredSpecials,
    triggeredKinds,
    totalScore,
    focusIdx: focusIdx >= 0 ? focusIdx : 0,
  };
}

/** Resolve a single-cell Hammer booster strike (including chained special detonation). */
export function resolveHammerHit(
  cells: readonly number[],
  specials: readonly number[],
  specs: readonly GemSpec[],
  targetIdx: number,
): MatchResolution {
  const cleared = new Array<boolean>(BOARD_CELLS).fill(false);
  const detonated = new Array<boolean>(BOARD_CELLS).fill(false);
  const triggeredSpecials: number[] = [];
  const triggeredKinds: number[] = [];

  if (targetIdx >= 0 && targetIdx < BOARD_CELLS && cells[targetIdx] !== EMPTY) {
    cleared[targetIdx] = true;
    runSpecialDetonations(cells, specials, cleared, detonated, triggeredSpecials, triggeredKinds);
  }

  let clearedCount = 0;
  let basePoints = 0;
  for (let i = 0; i < BOARD_CELLS; i++) {
    if (!cleared[i]) continue;
    clearedCount++;
    const k = cells[i]!;
    if (k >= 0 && k < specs.length) basePoints += specs[k]!.baseScore;
  }
  let bonusPoints = 0;
  for (let t = 0; t < triggeredSpecials.length; t++) {
    bonusPoints += specialDetonateBonus(triggeredKinds[t]!, cells[triggeredSpecials[t]!]!, specs);
  }

  return {
    cleared,
    clearedCount,
    spawnedSpecials: [],
    triggeredSpecials,
    triggeredKinds,
    totalScore: basePoints + bonusPoints,
    focusIdx: targetIdx >= 0 && targetIdx < BOARD_CELLS ? targetIdx : 0,
  };
}

/** Drop remaining gems down each column and refill from top using og.Rng. */
export function applyGravityAndRefill(
  cells: number[],
  specials: number[],
  rng: RngLike,
): { cells: number[]; specials: number[]; fallFrom: number[] } {
  const nextCells = new Array<number>(BOARD_CELLS).fill(EMPTY);
  const nextSpecials = new Array<number>(BOARD_CELLS).fill(SPECIAL_NONE);
  const fallFrom = new Array<number>(BOARD_CELLS).fill(0);

  for (let c = 0; c < BOARD_SIZE; c++) {
    let writeRow = BOARD_SIZE - 1;
    for (let r = BOARD_SIZE - 1; r >= 0; r--) {
      const idx = cellIndex(r, c);
      if (cells[idx] !== EMPTY) {
        const target = cellIndex(writeRow, c);
        nextCells[target] = cells[idx]!;
        nextSpecials[target] = specials[idx]!;
        fallFrom[target] = r;
        writeRow--;
      }
    }
    let spawnOrder = 0;
    for (let r = writeRow; r >= 0; r--) {
      spawnOrder++;
      const target = cellIndex(r, c);
      nextCells[target] = rng.integer(0, GEM_COUNT - 1);
      nextSpecials[target] = SPECIAL_NONE;
      fallFrom[target] = -spawnOrder;
    }
  }

  return { cells: nextCells, specials: nextSpecials, fallFrom };
}
