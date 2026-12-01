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
export const SPECIAL_CROSS = 3;

export const INITIAL_MOVES = 7;
export const TARGET_SCORE = 2300;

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
}

export function specialKindFromName(name: string): number {
  if (name === "row") return SPECIAL_ROW;
  if (name === "col") return SPECIAL_COL;
  if (name === "cross") return SPECIAL_CROSS;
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
  if (specials[a]! > 0 && specials[b]! > 0) return true;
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
  readonly totalScore: number;
  readonly focusIdx: number;
}

/**
 * Resolve all horizontal/vertical 3+ matches, match-4+ special upgrades,
 * and chained line/cross special detonations.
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

  // Special + Special direct swap combo triggers both immediately.
  if (
    swapA !== NONE &&
    swapB !== NONE &&
    areAdjacent(swapA, swapB) &&
    specials[swapA]! > 0 &&
    specials[swapB]! > 0
  ) {
    matched[swapA] = true;
    matched[swapB] = true;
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
      if (end - c >= 3) {
        for (let col = c; col < end; col++) matched[cellIndex(r, col)] = true;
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
      if (end - r >= 3) {
        for (let row = r; row < end; row++) matched[cellIndex(row, c)] = true;
      }
      r = end;
    }
  }

  // Find connected match groups of identical kind to detect match-4+ special upgrades.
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
    if (group.length >= 4) {
      // Prefer the swapped pivot cell if it belongs to this match group.
      let pivot = group[Math.floor(group.length / 2)]!;
      if (group.includes(swapB)) pivot = swapB;
      else if (group.includes(swapA)) pivot = swapA;
      // Only upgrade if pivot wasn't already a special gem about to detonate.
      if (specials[pivot] === SPECIAL_NONE) {
        const spec = specs[kind]!;
        spawnedSpecials.push({
          idx: pivot,
          kind,
          special: spec.specialKind || SPECIAL_ROW,
        });
      }
    }
  }

  // Detonate any special gems caught in the match (with chain reactions!).
  const cleared = [...matched];
  const detonated = new Array<boolean>(BOARD_CELLS).fill(false);
  const triggeredSpecials: number[] = [];
  let changed = true;
  while (changed) {
    changed = false;
    for (let i = 0; i < BOARD_CELLS; i++) {
      if (!cleared[i] || detonated[i] || specials[i] === SPECIAL_NONE) continue;
      detonated[i] = true;
      triggeredSpecials.push(i);
      const r = cellRow(i);
      const c = cellCol(i);
      const sp = specials[i]!;
      if (sp === SPECIAL_ROW || sp === SPECIAL_CROSS) {
        for (let col = 0; col < BOARD_SIZE; col++) {
          const t = cellIndex(r, col);
          if (!cleared[t] && cells[t] !== EMPTY) {
            cleared[t] = true;
            changed = true;
          }
        }
      }
      if (sp === SPECIAL_COL || sp === SPECIAL_CROSS) {
        for (let row = 0; row < BOARD_SIZE; row++) {
          const t = cellIndex(row, c);
          if (!cleared[t] && cells[t] !== EMPTY) {
            cleared[t] = true;
            changed = true;
          }
        }
      }
    }
  }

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
    bonusPoints += 80;
    if (focusIdx < 0) focusIdx = sp.idx;
  }
  for (const idx of triggeredSpecials) {
    const k = cells[idx]!;
    if (k >= 0 && k < specs.length) {
      bonusPoints += specs[k]!.specialBonus;
    }
  }

  const totalScore = Math.round((basePoints + bonusPoints) * Math.max(1, comboMultiplier));

  return {
    cleared,
    clearedCount,
    spawnedSpecials,
    triggeredSpecials,
    totalScore,
    focusIdx: focusIdx >= 0 ? focusIdx : 0,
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
