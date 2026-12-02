import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import {
  BOARD_CELLS,
  INITIAL_ICE_SLOTS,
  INITIAL_MOVES,
  SPECIAL_BOMB,
  SPECIAL_COL,
  SPECIAL_COLOR,
  SPECIAL_NONE,
  SPECIAL_ROW,
  TARGET_SCORE,
  hasMatchAt,
  hasValidMove,
  resolveHammerHit,
  resolveMatches,
  shuffleBoard,
  specialKindFromName,
  wouldSwapMatch,
  type GemSpec,
} from "../src/board.ts";

function buildSwapScript(
  swaps: readonly (readonly [readonly [number, number], readonly [number, number]])[],
  startTime = 1.05,
  startRow = 2,
  startCol = 2,
) {
  const cmds: string[] = [];
  let t = startTime;
  let curR = startRow;
  let curC = startCol;

  const tap = (key: string) => {
    cmds.push(`${t.toFixed(2)}:key_down:${key}`);
    cmds.push(`${(t + 0.04).toFixed(2)}:key_up:${key}`);
    t += 0.08;
  };

  for (const [[ar, ac], [br, bc]] of swaps) {
    while (curR < ar) { tap("KeyS"); curR++; }
    while (curR > ar) { tap("KeyW"); curR--; }
    while (curC < ac) { tap("KeyD"); curC++; }
    while (curC > ac) { tap("KeyA"); curC--; }
    tap("Space");
    if (br > ar) tap("KeyS");
    else if (br < ar) tap("KeyW");
    else if (bc > ac) tap("KeyD");
    else if (bc < ac) tap("KeyA");
    curR = br;
    curC = bc;
    t += 1.25;
  }

  return { cmds, endTime: t, curR, curC };
}

function buildHammerScript(
  targetRow: number,
  targetCol: number,
  startTime: number,
  startRow: number,
  startCol: number,
) {
  const cmds: string[] = [];
  let t = startTime;
  let curR = startRow;
  let curC = startCol;
  const tap = (key: string) => {
    cmds.push(`${t.toFixed(2)}:key_down:${key}`);
    cmds.push(`${(t + 0.04).toFixed(2)}:key_up:${key}`);
    t += 0.08;
  };
  while (curR < targetRow) { tap("KeyS"); curR++; }
  while (curR > targetRow) { tap("KeyW"); curR--; }
  while (curC < targetCol) { tap("KeyD"); curC++; }
  while (curC > targetCol) { tap("KeyA"); curC--; }
  tap("Digit1");
  tap("Space");
  t += 1.25;
  return { cmds, endTime: t, curR, curC };
}

test("puzzle-match verifies idle hint, invalid bounce, timed DamageNumbers, specials, ice clearing, Hammer booster, victory, reset, and determinism", async () => {
  // Wait > 4s idle (240 ticks) from 1.00 to 5.30 so idle hint triggers.
  const invalid = buildSwapScript([[[2, 2], [2, 3]]], 5.35, 2, 2);
  // First valid swap (3,3)<->(3,4): verify timed DamageNumbers persist across multiple ticks (>1 tick!).
  const firstSwap = buildSwapScript([[[3, 3], [3, 4]]], invalid.endTime + 0.1, invalid.curR, invalid.curC);
  const hitCheck1 = (firstSwap.endTime - 0.90).toFixed(2);
  const hitCheck2 = (firstSwap.endTime - 0.72).toFixed(2);
  const moreSwaps = buildSwapScript(
    [
      [[3, 4], [4, 4]],
      [[1, 4], [1, 5]],
      [[3, 3], [3, 4]],
      [[1, 5], [2, 5]],
      [[0, 2], [0, 3]],
    ],
    firstSwap.endTime + 0.1,
    firstSwap.curR,
    firstSwap.curC,
  );
  // Finish the last frosted tile (2,2) with the Hammer booster without spending a move.
  const hammer = buildHammerScript(2, 2, moreSwaps.endTime + 0.1, moreSwaps.curR, moreSwaps.curC);
  const endT = hammer.endTime;

  const run = await runPlaytest({
    runs: 2,
    require: [
      "puzzle idle hint shown",
      "puzzle invalid swap rejected",
      "puzzle valid swap",
      "puzzle special created",
      "puzzle cascade matched",
      "puzzle ice cracked",
      "puzzle booster used",
      "puzzle goal reached",
    ],
    commands: [
      "0.10:kit_new",
      "1.00:expect:state:score==0",
      `1.00:expect:state:movesLeft==${INITIAL_MOVES}`,
      `1.00:expect:state:iceLeft==${INITIAL_ICE_SLOTS.length}`,
      "1.00:expect:state:ended==0",
      // 4-second idle hint triggers and picks a valid adjacent pair
      "5.30:expect:state:hintsShown>=1",
      "5.30:expect:state:hintA!=99",
      "5.30:expect:state:hintB!=99",
      ...invalid.cmds,
      `${invalid.endTime.toFixed(2)}:expect:state:invalidSwaps==1`,
      `${invalid.endTime.toFixed(2)}:expect:state:movesLeft==${INITIAL_MOVES}`,
      `${invalid.endTime.toFixed(2)}:expect:state:hintA==99`,
      `${invalid.endTime.toFixed(2)}:expect:state:score==0`,
      ...firstSwap.cmds,
      // Timed DamageNumbers must remain mounted across multiple simulation ticks (>1 tick)
      `${hitCheck1}:expect:state:activeHits>=1`,
      `${hitCheck2}:expect:state:activeHits>=1`,
      ...moreSwaps.cmds,
      ...hammer.cmds,
      `${endT.toFixed(2)}:expect:state:score>=${TARGET_SCORE}`,
      `${endT.toFixed(2)}:expect:state:iceLeft==0`,
      `${endT.toFixed(2)}:expect:state:iceCracked==${INITIAL_ICE_SLOTS.length}`,
      `${endT.toFixed(2)}:expect:state:movesUsed==6`,
      `${endT.toFixed(2)}:expect:state:movesLeft==${INITIAL_MOVES - 6}`,
      `${endT.toFixed(2)}:expect:state:cascades>=1`,
      `${endT.toFixed(2)}:expect:state:maxCombo>=2`,
      `${endT.toFixed(2)}:expect:state:specialsCreated>=2`,
      `${endT.toFixed(2)}:expect:state:boostersUsed==1`,
      `${endT.toFixed(2)}:expect:state:ended==1`,
      // Verify deterministic New Game reset clears score, moves, ice, hints, boosters, and hits
      `${(endT + 0.10).toFixed(2)}:kit_new`,
      `${(endT + 1.05).toFixed(2)}:expect:state:score==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:movesLeft==${INITIAL_MOVES}`,
      `${(endT + 1.05).toFixed(2)}:expect:state:movesUsed==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:iceLeft==${INITIAL_ICE_SLOTS.length}`,
      `${(endT + 1.05).toFixed(2)}:expect:state:iceCracked==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:invalidSwaps==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:specialsCreated==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:hintsShown==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:boostersUsed==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:activeHits==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:ended==0`,
      `${(endT + 1.15).toFixed(2)}:quit`,
    ].join(";"),
  });

  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 120_000);

test("puzzle-match routes to game-over when moves run out with frosted tiles remaining and verifies Shuffle booster + determinism", async () => {
  const loseSwaps = buildSwapScript(
    [
      [[0, 2], [1, 2]],
      [[0, 0], [0, 1]],
      [[0, 0], [1, 0]],
      [[0, 0], [1, 0]],
      [[0, 2], [0, 3]],
      [[1, 3], [1, 4]],
      [[1, 4], [1, 5]],
      [[0, 3], [0, 4]],
      [[0, 4], [1, 4]],
      [[0, 4], [1, 4]],
    ],
    1.33,
    2,
    2,
  );
  const endT = loseSwaps.endTime;

  const run = await runPlaytest({
    runs: 2,
    require: [
      "puzzle booster used",
      "puzzle valid swap",
      "puzzle out of moves",
    ],
    commands: [
      "0.10:kit_new",
      // Trigger Shuffle booster before swaps (does not spend a move)
      "1.05:key_down:Digit2",
      "1.09:key_up:Digit2",
      "1.25:expect:state:shuffles==1",
      "1.25:expect:state:boostersUsed==1",
      `1.25:expect:state:movesLeft==${INITIAL_MOVES}`,
      ...loseSwaps.cmds,
      `${endT.toFixed(2)}:expect:state:movesLeft==0`,
      `${endT.toFixed(2)}:expect:state:movesUsed==${INITIAL_MOVES}`,
      `${endT.toFixed(2)}:expect:state:iceLeft>=1`,
      `${endT.toFixed(2)}:expect:state:ended==2`,
      `${(endT + 0.10).toFixed(2)}:kit_new`,
      `${(endT + 1.05).toFixed(2)}:expect:state:ended==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:movesLeft==${INITIAL_MOVES}`,
      `${(endT + 1.05).toFixed(2)}:expect:state:iceLeft==${INITIAL_ICE_SLOTS.length}`,
      `${(endT + 1.05).toFixed(2)}:expect:state:score==0`,
      `${(endT + 1.15).toFixed(2)}:quit`,
    ].join(";"),
  });

  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 120_000);

test("board logic creates shape-based specials (Row, Col, 3x3 Bomb, Color-Bomb), chains detonations, and shuffles deadlocks", () => {
  const specs: GemSpec[] = [
    { id: "ruby", nameKey: "", prefab: "", shape: "prism", baseScore: 50, specialKind: specialKindFromName("row"), specialBonus: 150, colorR: 1, colorG: 0.2, colorB: 0.2 },
    { id: "sapphire", nameKey: "", prefab: "", shape: "cube", baseScore: 55, specialKind: specialKindFromName("col"), specialBonus: 160, colorR: 0.2, colorG: 0.5, colorB: 1 },
    { id: "emerald", nameKey: "", prefab: "", shape: "diamond", baseScore: 60, specialKind: specialKindFromName("row"), specialBonus: 170, colorR: 0.2, colorG: 0.8, colorB: 0.4 },
    { id: "amber", nameKey: "", prefab: "", shape: "octahedron", baseScore: 65, specialKind: specialKindFromName("col"), specialBonus: 180, colorR: 1, colorG: 0.7, colorB: 0.1 },
    { id: "amethyst", nameKey: "", prefab: "", shape: "cylinder", baseScore: 70, specialKind: specialKindFromName("bomb"), specialBonus: 220, colorR: 0.7, colorG: 0.3, colorB: 1 },
  ];

  // Deadlocked board: repeating pattern with zero valid adjacent swaps.
  const deadlocked = new Array<number>(BOARD_CELLS);
  for (let r = 0; r < 6; r++) {
    for (let c = 0; c < 6; c++) {
      deadlocked[r * 6 + c] = (r * 2 + c) % 5;
    }
  }
  const noSpecials = new Array<number>(BOARD_CELLS).fill(SPECIAL_NONE);
  expect(hasValidMove(deadlocked, noSpecials)).toBe(false);

  // Deterministic LCG stand-in matching og.Rng's integer(low, high) contract.
  let seed = 1337;
  const rng = {
    integer(low: number, high: number) {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      return low + (seed % (high - low + 1));
    },
  };
  const shuffled = shuffleBoard(deadlocked, noSpecials, rng);
  expect(hasMatchAt(shuffled.cells)).toBe(false);
  expect(hasValidMove(shuffled.cells, shuffled.specials)).toBe(true);

  // 1. Match-4 horizontal -> SPECIAL_ROW
  const row4 = [...deadlocked];
  row4[6] = 0; row4[7] = 0; row4[8] = 0; row4[9] = 0;
  const r4 = resolveMatches(row4, noSpecials, specs, 1, 7, 8);
  expect(r4.spawnedSpecials.some((s) => s.special === SPECIAL_ROW)).toBe(true);

  // 2. Match-4 vertical -> SPECIAL_COL
  const col4 = [...deadlocked];
  col4[1] = 1; col4[7] = 1; col4[13] = 1; col4[19] = 1;
  const c4 = resolveMatches(col4, noSpecials, specs, 1, 7, 13);
  expect(c4.spawnedSpecials.some((s) => s.special === SPECIAL_COL)).toBe(true);

  // 3. L/T-shape match -> SPECIAL_BOMB (3x3)
  const ltBoard = [...deadlocked];
  ltBoard[6] = 2; ltBoard[7] = 2; ltBoard[8] = 2;
  ltBoard[14] = 2; ltBoard[20] = 2; // L-corner at (1,2) = idx 8
  const ltRes = resolveMatches(ltBoard, noSpecials, specs, 1, 8, 14);
  expect(ltRes.spawnedSpecials.some((s) => s.special === SPECIAL_BOMB)).toBe(true);

  // 4. Match-5 in a line -> SPECIAL_COLOR (Prismatic Color-Bomb)
  const line5 = [...deadlocked];
  line5[12] = 3; line5[13] = 3; line5[14] = 3; line5[15] = 3; line5[16] = 3;
  const c5 = resolveMatches(line5, noSpecials, specs, 1, 14, 15);
  expect(c5.spawnedSpecials.some((s) => s.special === SPECIAL_COLOR)).toBe(true);

  // 5. Swapping Prismatic Color-Bomb with any adjacent gem clears all gems of that color!
  const cbSpecials = [...noSpecials];
  cbSpecials[14] = SPECIAL_COLOR;
  expect(wouldSwapMatch(deadlocked, cbSpecials, 14, 15)).toBe(true);
  const targetColor = deadlocked[15]!;
  const expectedColorCount = deadlocked.filter((k) => k === targetColor).length;
  const cbRes = resolveMatches(deadlocked, cbSpecials, specs, 1, 14, 15);
  expect(cbRes.triggeredSpecials).toContain(14);
  expect(cbRes.clearedCount).toBeGreaterThanOrEqual(expectedColorCount);

  // 6. Special row-clear chaining into col-clear and 3x3 bomb!
  const chainBoard = [...deadlocked];
  chainBoard[6] = 0; chainBoard[7] = 0; chainBoard[8] = 0;
  const chainSpecials = new Array<number>(BOARD_CELLS).fill(SPECIAL_NONE);
  chainSpecials[7] = SPECIAL_ROW;
  chainSpecials[11] = SPECIAL_COL;
  chainSpecials[29] = SPECIAL_BOMB;
  const chainRes = resolveMatches(chainBoard, chainSpecials, specs, 2, 6, 7);
  expect(chainRes.triggeredSpecials.length).toBe(3);
  expect(chainRes.clearedCount).toBeGreaterThanOrEqual(14);
  expect(chainRes.totalScore).toBeGreaterThan(2000);

  // 7. Hammer booster clears target and chains any special on that cell.
  const hammerRes = resolveHammerHit(deadlocked, chainSpecials, specs, 29);
  expect(hammerRes.triggeredSpecials).toContain(29);
  expect(hammerRes.clearedCount).toBe(6);
});
