// The records: a race's best lap goes to the `laps` leaderboard and into the
// `records` save slot; relaunched, the title reads it back (world.openSave of
// the slot's text).
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface UiDump {
  elements: { text?: string; x: number; y: number; width: number; height: number }[];
}

const ALWAYS = ["entity:car:og.Transform.position.y>-1", "state:kmh<250"];
/** Two whole laps and a relaunch: longer than a playtest's default ten minutes on a shared GPU. */
const LONG = 1_800_000;

describe("records", () => {
  test("the best lap reaches the leaderboard and the save, and is the title's record after a relaunch", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "640x360",
      invariants: ALWAYS,
      budget: budget("prepass", "main", "overlay", "gi-probes", "reflection-probes"),
      require: ["the leaderboard takes the best lap", "the records come back from the save"],
      store: "keep",
      platform: { player: { name: "Test Driver" } },
      commands: [
        "0:race:coupe:1",
        "0:show:playing",
        "1:autopilot",
        // A slower rival is still on the course when the player's record is posted.
        "2:set:rival.Pilot.cruise=10",
        "26.0:expect:state:phase==4",
        "29.0:expect:entity:rival:Racer.total==0",
        "29.0:expect:state:rank==1",
        "29.0:expect:state:recordCar==coupe",
        "29.0:expect:state:recordLap>15",
        "29.0:dump_ui:results.json",
        "29.1:quit",
      ].join(";"),
      then: [
        {
          // Relaunched: the title shows the record before any race.
          commands: ["0.5:expect:state:recordsLoaded==1", "0.5:expect:state:recordCar==coupe", "0.5:expect:state:screen==title", "0.5:dump_ui:title.json", "1.5:screenshot:title.png", "1.6:quit"].join(";"),
        },
      ],
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const results = run.json<UiDump>("results.json").elements.map((e) => e.text);
    expect(results).toContain("You win");
    expect(results).toContain("DNF");
    expect(run.then.length).toBe(1);
    // The record's line on the relaunched title, laid out on the screen.
    const record = run.then[0]!.json<UiDump>("title.json").elements.find((e) => e.text?.startsWith("Best lap 0:") && e.text.endsWith("in the Coupe"));
    expect(record, "the record on the title").toBeDefined();
    expect(record!.width > 0 && record!.y >= 0 && record!.y + record!.height <= 360, "the record's line on screen").toBe(true);
    const relaunched = run.then[0]!;
    relaunched.frame("title.png", () => {
      expect(relaunched.pixels("title.png").width).toBe(640);
    });
  }, LONG);
});
