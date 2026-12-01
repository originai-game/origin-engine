import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import {
  BOARD_CELLS,
  SPECIAL_COL,
  SPECIAL_CROSS,
  SPECIAL_NONE,
  SPECIAL_ROW,
  hasMatchAt,
  hasValidMove,
  resolveMatches,
  shuffleBoard,
  specialKindFromName,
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

  return { cmds, endTime: t };
}

test("puzzle-match verifies invalid-swap bounce-back, Match-4+ specials, cascade combos, victory routing, kit_new reset and dual-run determinism", async () => {
  // Invalid swap (2,2)<->(2,3) first, then 6 valid swaps reaching target score 2300.
  const invalid = buildSwapScript([[[2, 2], [2, 3]]], 1.05, 2, 2);
  const winSwaps = buildSwapScript(
    [
      [[3, 3], [3, 4]],
      [[3, 4], [4, 4]],
      [[1, 4], [1, 5]],
      [[3, 3], [3, 4]],
      [[1, 5], [2, 5]],
      [[0, 2], [0, 3]],
    ],
    invalid.endTime + 0.1,
    2,
    3,
  );
  const endT = winSwaps.endTime;

  const run = await runPlaytest({
    runs: 2,
    require: [
      "puzzle invalid swap rejected",
      "puzzle valid swap",
      "puzzle special created",
      "puzzle cascade matched",
      "puzzle goal reached",
    ],
    commands: [
      "0.10:kit_new",
      "1.00:expect:state:score==0",
      "1.00:expect:state:movesLeft==7",
      "1.00:expect:state:ended==0",
      ...invalid.cmds,
      `${invalid.endTime.toFixed(2)}:expect:state:invalidSwaps==1`,
      `${invalid.endTime.toFixed(2)}:expect:state:movesLeft==7`,
      `${invalid.endTime.toFixed(2)}:expect:state:score==0`,
      ...winSwaps.cmds,
      `${endT.toFixed(2)}:expect:state:score>=2300`,
      `${endT.toFixed(2)}:expect:state:movesLeft==1`,
      `${endT.toFixed(2)}:expect:state:movesUsed==6`,
      `${endT.toFixed(2)}:expect:state:cascades>=1`,
      `${endT.toFixed(2)}:expect:state:maxCombo>=2`,
      `${endT.toFixed(2)}:expect:state:specialsCreated>=2`,
      `${endT.toFixed(2)}:expect:state:ended==1`,
      // Verify deterministic New Game reset clears score, moves, specials and board state.
      `${(endT + 0.10).toFixed(2)}:kit_new`,
      `${(endT + 1.05).toFixed(2)}:expect:state:score==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:movesLeft==7`,
      `${(endT + 1.05).toFixed(2)}:expect:state:movesUsed==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:invalidSwaps==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:specialsCreated==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:cascades==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:ended==0`,
      `${(endT + 1.15).toFixed(2)}:quit`,
    ].join(";"),
  });

  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 45_000);

test("puzzle-match routes to game-over when moves run out below target score deterministically", async () => {
  const loseSwaps = buildSwapScript(
    [
      [[0, 4], [1, 4]],
      [[2, 4], [3, 4]],
      [[4, 2], [5, 2]],
      [[1, 0], [2, 0]],
      [[0, 2], [0, 3]],
      [[1, 1], [1, 2]],
      [[1, 4], [2, 4]],
    ],
    1.05,
    2,
    2,
  );
  const endT = loseSwaps.endTime;

  const run = await runPlaytest({
    runs: 2,
    require: [
      "puzzle valid swap",
      "puzzle cascade matched",
      "puzzle out of moves",
    ],
    commands: [
      "0.10:kit_new",
      ...loseSwaps.cmds,
      `${endT.toFixed(2)}:expect:state:movesLeft==0`,
      `${endT.toFixed(2)}:expect:state:movesUsed==7`,
      `${endT.toFixed(2)}:expect:state:score<2300`,
      `${endT.toFixed(2)}:expect:state:cascades>=2`,
      `${endT.toFixed(2)}:expect:state:maxCombo>=3`,
      `${endT.toFixed(2)}:expect:state:ended==2`,
      `${(endT + 0.10).toFixed(2)}:kit_new`,
      `${(endT + 1.05).toFixed(2)}:expect:state:ended==0`,
      `${(endT + 1.05).toFixed(2)}:expect:state:movesLeft==7`,
      `${(endT + 1.05).toFixed(2)}:expect:state:score==0`,
      `${(endT + 1.15).toFixed(2)}:quit`,
    ].join(";"),
  });

  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 45_000);

test("board logic deterministically shuffles deadlocks and chains special line-clears", () => {
  const specs: GemSpec[] = [
    { id: "ruby", nameKey: "", prefab: "", shape: "prism", baseScore: 50, specialKind: specialKindFromName("row"), specialBonus: 150 },
    { id: "sapphire", nameKey: "", prefab: "", shape: "cube", baseScore: 55, specialKind: specialKindFromName("col"), specialBonus: 160 },
    { id: "emerald", nameKey: "", prefab: "", shape: "diamond", baseScore: 60, specialKind: specialKindFromName("row"), specialBonus: 170 },
    { id: "amber", nameKey: "", prefab: "", shape: "octahedron", baseScore: 65, specialKind: specialKindFromName("col"), specialBonus: 180 },
    { id: "amethyst", nameKey: "", prefab: "", shape: "cylinder", baseScore: 70, specialKind: specialKindFromName("cross"), specialBonus: 220 },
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

  // Special row-clear chaining into a col-clear and cross-clear.
  const board = [...deadlocked];
  board[6] = 0;
  board[7] = 0;
  board[8] = 0;
  const specials = new Array<number>(BOARD_CELLS).fill(SPECIAL_NONE);
  specials[7] = SPECIAL_ROW;
  specials[11] = SPECIAL_COL;
  specials[29] = SPECIAL_CROSS;
  const res = resolveMatches(board, specials, specs, 2, 6, 7);
  expect(res.triggeredSpecials.length).toBe(3);
  expect(res.clearedCount).toBeGreaterThanOrEqual(15);
  expect(res.totalScore).toBeGreaterThan(2000);
});
