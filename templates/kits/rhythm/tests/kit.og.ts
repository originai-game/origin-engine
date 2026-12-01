import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

const LANE_KEYS = ["KeyD", "KeyF", "KeyJ", "KeyK"] as const;

// Mirrors content/kit/tables/chart.ts (120 BPM at 60 Hz fixed ticks).
const CHART: ReadonlyArray<readonly [tick: number, lane: number, kind: number]> = [
  [90, 0, 0],
  [120, 1, 0],
  [150, 2, 0],
  [180, 3, 1],
  [210, 2, 0],
  [225, 1, 0],
  [240, 0, 1],
  [270, 1, 0],
  [285, 2, 0],
  [300, 3, 1],
  [330, 0, 0],
  [345, 2, 0],
  [360, 1, 0],
  [375, 3, 1],
  [390, 2, 0],
  [405, 0, 0],
  [420, 3, 1],
  [435, 1, 0],
  [450, 0, 0],
  [465, 1, 0],
  [480, 2, 0],
  [495, 3, 1],
  [525, 1, 0],
  [555, 2, 1],
];

// 0.1s kit_new + 0.8s loading hold = ~0.92s start of playing tick 0.
const PLAY_START_SEC = 0.92;

test("timed hits (Perfect/Great), Accent & Fever Status progression, song clear, kit_new reset and dual-run determinism", async () => {
  const cmds: string[] = ["0.1:kit_new"];

  CHART.forEach(([tick, lane], idx) => {
    // Deliberately tap notes 1 & 2 slightly late (+0.10s = 6 ticks) to verify Great window alongside Perfect hits.
    const offsetSec = idx === 1 || idx === 2 ? 0.10 : 0.0;
    const at = PLAY_START_SEC + tick / 60 + offsetSec;
    if (idx === 4) {
      // Exercise touch/UI lane intent path on note 4.
      cmds.push(`${at.toFixed(2)}:rhythm_tap:${lane}`);
    } else {
      const key = LANE_KEYS[lane]!;
      cmds.push(`${at.toFixed(2)}:key_down:${key}`);
      cmds.push(`${(at + 0.05).toFixed(2)}:key_up:${key}`);
    }
  });

  // Check active Fever Status multiplier mid-song (after first 7 hits fill Fever to 100%).
  cmds.push("5.60:expect:state:feverTriggers>=1");
  cmds.push("5.60:expect:state:feverMult==2");
  cmds.push("5.60:expect:state:statMult==2");

  // Song completes after final note at tick 555 (~10.17s).
  cmds.push("10.80:expect:state:hits==24");
  cmds.push("10.80:expect:state:perfects>=18");
  cmds.push("10.80:expect:state:greats>=2");
  cmds.push("10.80:expect:state:accentHits==7");
  cmds.push("10.80:expect:state:misses==0");
  cmds.push("10.80:expect:state:maxCombo==24");
  cmds.push("10.80:expect:state:score>=15000");
  cmds.push("10.80:expect:state:feverTriggers>=1");
  cmds.push("10.80:expect:state:feverTicks>=1");
  cmds.push("10.80:expect:state:ended==1");

  // Verify deterministic New Game reset restores clean run state.
  cmds.push("11.00:kit_new");
  cmds.push("12.00:expect:state:hits==0");
  cmds.push("12.00:expect:state:misses==0");
  cmds.push("12.00:expect:state:score==0");
  cmds.push("12.00:expect:state:combo==0");
  cmds.push("12.00:expect:state:life==100");
  cmds.push("12.00:expect:state:feverTriggers==0");
  cmds.push("12.00:expect:state:ended==0");
  cmds.push("12.10:quit");

  cmds.sort((a, b) => Number.parseFloat(a.split(":")[0]!) - Number.parseFloat(b.split(":")[0]!));

  const run = await runPlaytest({
    runs: 2,
    require: ["note hit", "perfect hit", "great hit", "fever activated", "song completed"],
    commands: cmds.join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 60_000);

test("repeated misses drain life to zero and trigger game-over with clean kit_new reset", async () => {
  const run = await runPlaytest({
    require: ["note missed", "stage failed"],
    commands: [
      "0.1:kit_new",
      // Let the first 5 notes pass unhit: 5 * 20 HP loss drains life 100 -> 0 by ~4.7s.
      "5.4:expect:state:hits==0",
      "5.4:expect:state:misses>=5",
      "5.4:expect:state:life==0",
      "5.4:expect:state:ended==2",
      // Reset via kit_new and verify clean state recovery.
      "5.6:kit_new",
      "6.6:expect:state:life==100",
      "6.6:expect:state:misses==0",
      "6.6:expect:state:ended==0",
      "6.7:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 60_000);
