import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

const LANE_KEYS = ["KeyD", "KeyF", "KeyJ", "KeyK"] as const;

// Mirrors content/kit/tables/chart.ts (120 BPM at 60 Hz fixed ticks).
// [tick, lane, kind (0=tap, 1=accent, 2=hold), durationTicks]
const CHART: ReadonlyArray<readonly [tick: number, lane: number, kind: number, durationTicks: number]> = [
  // Phrase 1: Intro Groove
  [90, 0, 0, 0],
  [120, 1, 0, 0],
  [150, 2, 0, 0],
  [180, 3, 1, 0],
  [210, 2, 0, 0],
  [225, 1, 0, 0],
  [240, 0, 1, 0],
  [270, 1, 0, 0],
  [285, 2, 0, 0],
  [300, 3, 1, 0],
  [330, 2, 0, 0],
  [345, 0, 0, 0],
  [360, 1, 0, 0],
  [390, 2, 0, 0],
  [420, 0, 1, 0],
  [420, 3, 1, 0],
  [450, 1, 0, 0],
  [465, 2, 0, 0],

  // Phrase 2: Chord Pulse
  [480, 0, 0, 0],
  [480, 2, 0, 0],
  [510, 3, 0, 0],
  [540, 1, 0, 0],
  [540, 3, 0, 0],
  [570, 0, 0, 0],
  [600, 1, 1, 0],
  [600, 2, 1, 0],
  [630, 0, 0, 0],
  [645, 1, 0, 0],
  [660, 2, 0, 0],
  [675, 3, 1, 0],
  [705, 2, 0, 0],
  [720, 0, 0, 0],
  [720, 3, 0, 0],
  [750, 1, 0, 0],
  [765, 2, 0, 0],
  [780, 3, 1, 0],
  [810, 1, 0, 0],
  [840, 0, 2, 45],
  [900, 3, 2, 45],

  // Phrase 3: Sustain Bridge
  [960, 1, 2, 60],
  [1035, 2, 0, 0],
  [1050, 3, 1, 0],
  [1080, 2, 2, 60],
  [1155, 1, 0, 0],
  [1170, 0, 1, 0],
  [1200, 0, 2, 45],
  [1260, 1, 0, 0],
  [1260, 2, 0, 0],
  [1290, 3, 1, 0],
  [1320, 0, 2, 60],
  [1320, 3, 2, 60],
  [1410, 1, 0, 0],
  [1425, 2, 0, 0],

  // Phrase 4: Neon Climax
  [1440, 0, 1, 0],
  [1440, 3, 1, 0],
  [1470, 2, 0, 0],
  [1485, 1, 0, 0],
  [1500, 0, 0, 0],
  [1515, 1, 0, 0],
  [1530, 2, 0, 0],
  [1545, 3, 1, 0],
  [1560, 1, 0, 0],
  [1560, 2, 0, 0],
  [1590, 0, 0, 0],
  [1620, 0, 1, 0],
  [1620, 2, 1, 0],
  [1650, 3, 0, 0],
  [1680, 1, 2, 45],
  [1740, 2, 2, 45],
  [1800, 0, 1, 0],
  [1800, 3, 1, 0],
];

// 0.1s kit_new + 0.8s loading hold = ~0.92s start of playing tick 0.
const PLAY_START_SEC = 0.92;

test("tap, double-chord & hold notes, Fever Status/Stat, RhythmResults clear, kit_new reset and dual-run determinism", async () => {
  const cmds: string[] = ["0.10:kit_new"];

  CHART.forEach(([tick, lane, _kind, durationTicks], idx) => {
    // Deliberately tap notes 1 & 2 slightly late (+0.07s = ~4 ticks) to verify Great window alongside Perfect hits.
    const offsetSec = idx === 1 || idx === 2 ? 0.07 : 0.0;
    const at = PLAY_START_SEC + tick / 60 + offsetSec;
    if (durationTicks > 0) {
      const releaseAt = PLAY_START_SEC + (tick + durationTicks + 2) / 60;
      if (idx === 37) {
        // Exercise UI/touch hold intent path on the first hold note.
        cmds.push(`${at.toFixed(2)}:rhythm_hold_down:${lane}`);
        cmds.push(`${releaseAt.toFixed(2)}:rhythm_hold_up:${lane}`);
      } else {
        const key = LANE_KEYS[lane]!;
        cmds.push(`${at.toFixed(2)}:key_down:${key}`);
        cmds.push(`${releaseAt.toFixed(2)}:key_up:${key}`);
      }
    } else if (idx === 4) {
      // Exercise touch/UI single tap intent path on note 4.
      cmds.push(`${at.toFixed(2)}:rhythm_tap:${lane}`);
    } else {
      const key = LANE_KEYS[lane]!;
      cmds.push(`${at.toFixed(2)}:key_down:${key}`);
      cmds.push(`${(at + 0.05).toFixed(2)}:key_up:${key}`);
    }
  });

  // Check active Fever Status multiplier mid-song (after early Perfects + Accents fill Fever to 100%).
  cmds.push("6.20:expect:state:feverTriggers>=1");
  cmds.push("6.20:expect:state:feverMult==2");
  cmds.push("6.20:expect:state:statMult==2");

  // Song completes after final chord at tick 1800 (~30.92s).
  cmds.push("31.60:expect:state:hits==71");
  cmds.push("31.60:expect:state:perfects>=65");
  cmds.push("31.60:expect:state:greats>=2");
  cmds.push("31.60:expect:state:accentHits==19");
  cmds.push("31.60:expect:state:chordHits>=8");
  cmds.push("31.60:expect:state:holdStarts==9");
  cmds.push("31.60:expect:state:holdsCompleted==9");
  cmds.push("31.60:expect:state:holdTicks>=30");
  cmds.push("31.60:expect:state:misses==0");
  cmds.push("31.60:expect:state:maxCombo==71");
  cmds.push("31.60:expect:state:score>=60000");
  cmds.push("31.60:expect:state:feverTriggers>=2");
  cmds.push("31.60:expect:state:feverTicks>=2");
  cmds.push("31.60:expect:state:ended==1");

  // Verify deterministic New Game reset restores clean run state.
  cmds.push("31.80:kit_new");
  cmds.push("32.80:expect:state:hits==0");
  cmds.push("32.80:expect:state:misses==0");
  cmds.push("32.80:expect:state:score==0");
  cmds.push("32.80:expect:state:combo==0");
  cmds.push("32.80:expect:state:life==100");
  cmds.push("32.80:expect:state:feverTriggers==0");
  cmds.push("32.80:expect:state:holdsCompleted==0");
  cmds.push("32.80:expect:state:ended==0");
  cmds.push("32.90:quit");

  cmds.sort((a, b) => Number.parseFloat(a.split(":")[0]!) - Number.parseFloat(b.split(":")[0]!));

  const run = await runPlaytest({
    runs: 2,
    require: [
      "note hit",
      "perfect hit",
      "great hit",
      "double chord hit",
      "hold started",
      "hold completed",
      "fever activated",
      "song completed",
    ],
    commands: cmds.join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 240_000);

test("repeated misses drain life to zero and trigger game-over with clean kit_new reset", async () => {
  const run = await runPlaytest({
    require: ["note missed", "stage failed"],
    commands: [
      "0.10:kit_new",
      // Let the first 5 notes pass unhit: 5 * 20 HP loss drains life 100 -> 0 by ~4.6s.
      "5.40:expect:state:hits==0",
      "5.40:expect:state:misses>=5",
      "5.40:expect:state:life==0",
      "5.40:expect:state:ended==2",
      // Reset via kit_new and verify clean state recovery.
      "5.60:kit_new",
      "6.60:expect:state:life==100",
      "6.60:expect:state:misses==0",
      "6.60:expect:state:ended==0",
      "6.70:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 60_000);
