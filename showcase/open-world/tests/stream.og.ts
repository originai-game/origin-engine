// The island's tiles as `og test` streams them under a GPU tile budget of a
// quarter of a MiB, less than its whole pyramid: seen from the sea, then with
// the explorer set down at the island's far corners four times a second, then
// from a metre and a half over the first road. The island and the islet north
// of it hold more tiles than the decoded cache keeps (twice the budget), so a
// far corner's tiles are decoded again; the budget holds fewer tiles than are
// cached, after each move every tile the views want is held, and a view that
// stands still decodes nothing. Tiles stream on the renderer and no tick
// reads them, so the checks are dump_stream's.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

interface TerrainStream {
  mode: string;
  budget: number;
  terrains: number;
  fieldBytes: number;
  resident: number;
  waiting: number;
  inFlight: number;
  cached: number;
  decoded: number;
}

interface StreamDump {
  terrain: TerrainStream;
}

const CORNERS = ["90,60,-80", "-100,50,30", "60,50,70", "-60,60,-90", "0,70,-30"];

test("under a tile budget the island's tiles are held from the sea, at its corners and over the road", async () => {
  const run = await runPlaytest({
    runs: 1,
    invariants: ["entity:explorer:og.Transform.position.y>-15"],
    require: ["the island from the sea", "down the road"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0.05:show:playing",
      "0.1:terrain_stream:stream:0.25",
      "0.2:set:Vistas.index=0",
      "1.4:dump_stream:sea.json",
      "1.5:set:Vistas.index=-1",
      ...CORNERS.map((at, i) => `${(1.6 + i * 0.25).toFixed(2)}:teleport:explorer:${at}`),
      "3.0:dump_stream:corners.json",
      "3.1:set:Vistas.index=10",
      "4.4:dump_stream:road.json",
      "4.5:screenshot:road.png",
      "4.9:dump_stream:road-still.json",
      "5.0:quit",
    ].join(";"),
  });
  const sea = run.json<StreamDump>("sea.json").terrain;
  const corners = run.json<StreamDump>("corners.json").terrain;
  const road = run.json<StreamDump>("road.json").terrain;
  const still = run.json<StreamDump>("road-still.json").terrain;
  expect(run.quit, "the script reached quit").toBe(true);
  expect(sea.mode, "the island's tiles stream").toBe("stream");
  expect(sea.budget, "the tile budget is a quarter of a MiB").toBe(262144);
  expect(sea.terrains, "two terrains stream: the island and the islet north of it").toBe(2);
  expect(sea.fieldBytes, "its whole field is held for collision and edits").toBeGreaterThan(0);
  for (const t of [sea, corners, road]) {
    expect(t.resident, "the budget holds fewer tiles than are decoded").toBeLessThan(t.cached);
    expect(t.resident, "some of the island is held").toBeGreaterThan(0);
    expect(t.waiting, "every tile the views want is held").toBe(0);
    expect(t.inFlight, "no tile is still decoding").toBe(0);
  }
  expect(still.decoded, "a view that stands still decodes nothing").toBe(road.decoded);
  expect(still.cached, "the decoded cache stays as large as it was").toBe(sea.cached);
  run.frame("road.png", () => expect(run.png("road.png").width, "the road is drawn").toBe(1280));
});
