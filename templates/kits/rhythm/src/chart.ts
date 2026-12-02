import { og, type Color, type World } from "@origingame/engine";
import { ChartNoteRow } from "./schema/chart.ts";
import { must } from "./kit-support.ts";

export const LANE_COUNT = 4;
export const LANE_X = [-2.7, -0.9, 0.9, 2.7] as const;
export const LANE_ACTIONS = ["kit.lane0", "kit.lane1", "kit.lane2", "kit.lane3"] as const;
export const LANE_DEFAULT_KEYS = ["D", "F", "J", "K"] as const;
export const LANE_PITCHES = [0.89, 1.0, 1.19, 1.33] as const;
export const LANE_TINTS: readonly Color[] = [
  { r: 0.16, g: 0.88, b: 1.0 },
  { r: 0.22, g: 0.94, b: 0.68 },
  { r: 1.0, g: 0.80, b: 0.24 },
  { r: 1.0, g: 0.34, b: 0.72 },
];

export const TICK_RATE = 60;
export const BEAT_TICKS = 30; // 120 BPM at 60 Hz
export const STEP_TICKS = 15; // 8th-note grid (2 steps per beat)
export const BEAT_GRID_POOL = 8;

export const STRIKE_Z_3D = 2.6;
export const HORIZON_Z_3D = -28.5;
export const SPEED_3D = 12.0;

export const STRIKE_Y_2D = -3.4;
export const TOP_Y_2D = 8.2;
export const SPEED_2D = 5.4;

// Tighter, crisp arcade timing windows (±50ms / ±100ms / ±150ms at 60 Hz).
export const PERFECT_TICKS = 3;
export const GREAT_TICKS = 6;
export const GOOD_TICKS = 9;
export const EARLY_MISS_TICKS = 14;

export const HOLD_TICK_INTERVAL = 10;
export const HOLD_RELEASE_GRACE = 6;

export const MAX_LIFE = 100;
export const LIFE_MISS_LOSS = 20;
export const FEVER_DURATION_TICKS = 240;
export const FEVER_MANUAL_MIN = 50;

export interface ChartNoteSpec {
  readonly index: number;
  readonly tick: number;
  readonly lane: number;
  readonly kind: number;
  readonly durationTicks: number;
  readonly beat: number;
}

export function loadChartNotes(world: World): ChartNoteSpec[] {
  must(og.table.load(world, "base/kit/tables/chart", ChartNoteRow));
  const handles = must(og.table.rows(world, "base/kit/tables/chart"));
  return handles.map((handle, index) => {
    const row = must(og.table.get(world, handle, ChartNoteRow));
    return {
      index,
      tick: row.tick,
      lane: Math.max(0, Math.min(LANE_COUNT - 1, row.lane)),
      kind: row.kind,
      durationTicks: row.durationTicks,
      beat: row.beat,
    };
  });
}

export function comboTier(combo: number): number {
  if (combo >= 24) return 4;
  if (combo >= 12) return 3;
  if (combo >= 6) return 2;
  return 1;
}

export function gradeFor(accuracy: number, misses: number): string {
  if (accuracy >= 95 && misses === 0) return "S";
  if (accuracy >= 85) return "A";
  if (accuracy >= 70) return "B";
  return "C";
}

export function formatSongTime(seconds: number): string {
  const clamped = Math.max(0, seconds);
  const mins = Math.floor(clamped / 60);
  const secs = Math.floor(clamped % 60);
  return `${mins}:${secs < 10 ? "0" : ""}${secs}`;
}
