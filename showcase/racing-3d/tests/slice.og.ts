// A race of one lap in the coupe, driven by the autopilot: the countdown
// holds both cars and calls the beats, the gates time the lap and its
// splits, the line is crossed in slow motion under the finish shot, and the
// results ride the rail round the course with the race's times on screen.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface UiDump {
  elements: { text?: string; x: number; y: number }[];
}
interface Drawn {
  entities: { id: string; reason: string }[];
}

const ALWAYS = ["entity:car:og.Transform.position.y>-1", "entity:rival:og.Transform.position.y>-1", "state:kmh<250"];
/** Allow for a full rendered lap and its deterministic simulation replay. */
const LONG = 1_800_000;

describe("a race", () => {
  test("one lap against the rival: held on the grid, timed at every gate, finished in slow motion, then the results", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "1280x720",
      invariants: ALWAYS,
      require: [
        "the course is laid",
        "the countdown lets the cars go",
        "the player passes every gate",
        "the player completes a lap",
        "the player finishes the race",
        "the grid shot hands over to the chase",
        "the finish is shown slowed by the line",
        "the results ride the rail",
        "the music comes in on the bar",
        "the results dim the engines",
        "a car's own wheels are drawn from their poses",
        "the car fords the stream",
      ],
      budget: budget("prepass", "main", "overlay", "gi-probes", "reflection-probes"),
      commands: [
        "0:race:coupe:1",
        "0:show:playing",
        "1:autopilot",
        // On the grid, the countdown: both cars held, the grid shot live.
        "2.0:expect:state:phase==2",
        "2.0:expect:state:shot==cam/start",
        "2.0:expect:state:kmh<1",
        "2.0:dump_ui:grid.json",
        "2.0:screenshot:grid.png",
        "6.0:expect:state:phase==3",
        "6.0:expect:state:shot==cam/chase",
        "9.0:dump_drawn:portal.json",
        "9.0:screenshot:portal.png",
        "12.0:expect:state:onRoad==1",
        "12.0:dump_drawn:racing.json",
        "12.0:screenshot:racing.png",
        "15.0:expect:state:gates>=2",
        // Both hulls enter the water and drive out without stalling on the bank.
        "18.0:expect:entity:rival:og.Buoyancy.submerged>0",
        "18.6:expect:state:kmh>20",
        "19.0:expect:entity:car:og.Buoyancy.submerged>0",
        "19.0:screenshot:ford.png",
        "20.0:expect:entity:rival:og.Buoyancy.submerged==0",
        "20.0:expect:entity:car:og.Buoyancy.submerged==0",
        "20.0:expect:state:kmh>20",
        // The line: slow motion under the finish shot, then the results on the rail.
        "26.0:expect:state:phase==4",
        "26.0:expect:state:timeScale>0.29",
        "26.0:expect:state:timeScale<0.31",
        "26.0:expect:state:lastLap>15",
        "26.0:expect:state:lastLap<30",
        "26.0:expect:entity:rival:Racer.total>0",
        "26.0:expect:state:wading>0",
        "29.0:expect:state:screen==results",
        "29.0:expect:state:slow==0",
        "29.0:expect:state:timeScale==1",
        "29.0:get:Race:finish.json",
        "29.0:dump_ui:results.json",
        "29.0:screenshot:results.png",
        "29.1:ui:activate:#again",
        "29.5:expect:state:phase==2",
        "29.5:expect:state:kmh<1",
        "29.6:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const gauges = run.json<UiDump>("grid.json").elements;
    const grid = gauges.map((e) => e.text ?? "");
    expect(grid, "the HUD's place and lap").toContain("P1");
    expect(grid).toContain("Lap 1/1");
    for (const unit of ["Gear", "km/h"]) expect(gauges.find((e) => e.text === unit)?.x, "both dials stay in the right quarter").toBeGreaterThan(960);
    const elements = run.json<UiDump>("results.json").elements;
    const results = elements.map((e) => e.text ?? "");
    expect(results).toContain("Second place");
    const times = elements.filter((e) => /^0:\d\d\.\d\d$/.test(e.text ?? "")).sort((a, b) => a.y - b.y);
    expect(times).toHaveLength(2);
    expect(times[0]!.text! < times[1]!.text!, "the rival finished first").toBe(true);
    expect(results).toContain("P2");
    expect(results).toContain("You");
    expect(results).toContain("Rival");
    const { total } = run.json<{ value: { total: number } }>("finish.json").value;
    expect(times[1]!.text, "the player's final race clock").toBe(`0:${(Math.floor(total * 100) / 100).toFixed(2)}`);
    expect(results).toContain(`Best lap ${times[1]!.text}`);
    run.frame(["grid.png", "portal.png", "racing.png", "ford.png", "results.png"], () => {
      expect(run.json<Drawn>("portal.json").entities.find((e) => e.id === "tunnel/roof")?.reason).toBe("drawn");
      // On the road (gravel under the car), the chase shot draws the car and the hills the road is painted on.
      const drawn = run.json<Drawn>("racing.json").entities;
      for (const id of ["car/body", "hills"]) expect(drawn.find((e) => e.id === id)?.reason, id).toBe("drawn");
      expect(run.pixels("results.png").width).toBe(1280);
    });
  }, LONG);
});
