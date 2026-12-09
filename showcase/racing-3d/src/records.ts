// The records: the best lap and the car it was set in, kept in a platform
// save slot as a save of the Records resource alone (world.snapshot of a
// selection), read back at launch through world.openSave without restoring it. A finished race's best lap goes to the `laps`
// leaderboard, lowest first.
import { defineResource, defineSystem, f32, og, str, u32, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { LapCompleted, Race, RaceFinished } from "./race.ts";

const SLOT = "records";
const BOARD = "laps";

/** The player's records, and the platform requests that keep them. */
export const Records = defineResource("Records", {
  bestLap: f32(),
  car: str(16),
  rank: u32(),
  loaded: u32(),
  loading: u32(),
  posting: u32(),
});

/** Ask the platform for the saved records. */
function load(world: World, records: { loading: number }): void {
  records.loading = must(og.platform.loadSlot(world, { slot: SLOT }));
}

export function startRecords(world: World): void {
  load(world, must(world.resource(Records)));
}

interface SavedRecords {
  bestLap: number;
  car: string;
}

export const RecordKeeper = defineSystem(
  "RecordKeeper",
  { reads: [og.PlatformAnswered, og.WorldRestored, LapCompleted, RaceFinished, Race], writes: [Records], after: ["Laps"] },
  (_q, _t, world) => {
    const records = must(world.resource(Records));
    // A restored world (a new game) may predate the answer: it asks again.
    for (const _ of world.events(og.WorldRestored)) if (records.loaded === 0) load(world, records);
    for (const answered of world.events(og.PlatformAnswered)) {
      const result = og.platform.result(world, answered.request);
      if (result === null) continue;
      if (answered.request === records.loading) {
        records.loaded = 1;
        const text = result.ok ? (result.data as { text: string | null }).text : null;
        if (text === null) continue;
        const save = must(world.openSave(text));
        const saved = must(save.records("Records"))[0]?.value as unknown as SavedRecords | undefined;
        save.close();
        if (saved === undefined) continue;
        if (records.bestLap === 0 || (saved.bestLap > 0 && saved.bestLap < records.bestLap)) {
          records.bestLap = saved.bestLap;
          records.car = saved.car;
        }
        og.assert.reachable("the records come back from the save", { bestLap: saved.bestLap });
      } else if (answered.request === records.posting && result.ok) {
        records.rank = (result.data as { rank: number | null }).rank ?? 0;
        og.assert.reachable("the leaderboard takes the best lap", { rank: records.rank });
      }
    }
    let changed = false;
    for (const lap of world.events(LapCompleted)) {
      if (records.bestLap !== 0 && lap.seconds >= records.bestLap) continue;
      records.bestLap = lap.seconds;
      records.car = must(world.resource(Race)).car;
      changed = true;
    }
    for (const finished of world.events(RaceFinished)) {
      records.posting = must(og.platform.leaderboardSubmit(world, { board: BOARD, score: finished.bestLap, order: "asc" }));
      changed = true;
    }
    // The save is the system's last write.
    if (changed) {
      const text = must(world.snapshot({ resources: [Records] }));
      must(og.platform.saveSlot(world, { slot: SLOT, text, meta: { bestLap: records.bestLap, car: records.car } }));
    }
  },
);

export function recordsFacts(world: World) {
  const r = must(world.resource(Records));
  return { recordLap: Number(r.bestLap.toFixed(3)), recordCar: r.car, rank: r.rank, recordsLoaded: r.loaded };
}
