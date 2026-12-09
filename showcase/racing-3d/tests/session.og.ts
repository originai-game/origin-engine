// The session: a race put back to the last gate the player passed (`reset`,
// R), and a new game that is the world as it started.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface Drawn {
  entities: { id: string; reason: string }[];
}

const ALWAYS = ["entity:car:og.Transform.position.y>-1", "state:kmh<250"];
/** Most of a lap, drawn, twice: longer than a playtest's default ten minutes on a shared GPU. */
const LONG = 1_200_000;

describe("checkpoints and new games", () => {
  test("R puts the race back to the last gate, both cars and the clock with it", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "640x360",
      invariants: ALWAYS,
      require: ["the race is put back to a gate"],
      budget: budget("prepass", "main", "overlay", "gi-probes", "reflection-probes"),
      commands: [
        "0:race:coupe:1",
        "0:show:playing",
        "1:autopilot",
        "11.0:expect:state:checkpointSaved==1",
        "11.0:expect:state:gates>=1",
        "11.5:key_down:KeyR",
        "11.6:key_up:KeyR",
        "11.8:expect:state:resets==1",
        "11.8:expect:state:phase==3",
        "11.8:expect:state:onRoad==1",
        "11.8:dump_drawn:reset.json",
        "11.8:screenshot:reset.png",
        // Put back again: the gate's save is kept.
        "12.0:reset",
        "12.2:expect:state:phase==3",
        "12.3:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.warnings.filter((w) => w.includes("reset")), "every reset found its save").toEqual([]);
    run.frame("reset.png", () => {
      // Put back on the road (gravel under the car) in the chase shot's view.
      expect(run.json<Drawn>("reset.json").entities.find((e) => e.id === "car/body")?.reason, "the car in view").toBe("drawn");
    });
  }, LONG);

  test("a new game after a race is the world as it started", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the course is laid"],
      // `newgame` restores before the next tick, so the new game's first tick is the one after the
      // command; the race starts after tick 0, which the fresh start compared against also plays.
      restart: { at: 8.017, keep: ["Records.loading", "Records.loaded", "Controls.loading"] },
      commands: ["0.1:race:coupe:1", "0.1:show:playing", "1:autopilot", "8:newgame", "8.2:expect:state:phase==0", "8.2:expect:state:screen==title", "8.3:quit"].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.restart?.ok, run.restart?.first ?? "").toBe(true);
  });
});
