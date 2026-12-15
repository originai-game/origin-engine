// The sea-grotto as `og test` plays it: og.procgen.terrainVolume cuts the
// island's cells over the tunnel and blowhole (cooked as hole edits), a stone
// dropped down the blowhole lands on the chamber's floor and stays there, and
// the hermit walks from the shore up the tunnel into the chamber on the cooked
// navmesh, its path running under the rock. Home, he sees the explorer come
// in by the mouth and goes to greet it (base/ai/hermit), and goes home again
// once it is gone. Two runs end on one hash; the mouth, the arch, the
// chamber, the blowhole and the greeting are framed for the eye.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

/** Inside the chamber, the way in from the mouth: in the hermit's sight. */

/** Seventeen seconds of island, drawn twice: longer than a playtest's default ten minutes on a shared GPU. */
const LONG = 1_200_000;

const shot = (at: number, index: number, png: string) => `${at}:set:Vistas.index=${index};${(at + 0.6).toFixed(2)}:screenshot:${png}`;

test("the grotto is cut, the stone lands on its floor and the hermit walks the cooked navmesh into the chamber and greets the explorer", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: ["the hermit reaches the chamber", "the hermit sees the explorer and comes to greet it", "the grotto's mouth", "the sea arch", "the grotto's chamber", "the blowhole"],
    invariants: ["state:pathComplete==1", "state:greetings<=1"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0.05:show:playing",
      "0.2:expect:state:blowholeOpen==1",
      "0.2:expect:state:pathComplete==1",
      "0.2:expect:state:pathBelow>0",
      // The chamber's floor is at 2 m: the stone rests within a metre of it.
      "3:expect:state:stoneY>1",
      "3:expect:state:stoneY<3",
      shot(3.2, 2, "mouth.png"),
      shot(4.0, 3, "arch.png"),
      shot(4.8, 4, "chamber.png"),
      shot(5.6, 5, "blowhole.png"),
      "9:expect:state:stoneY>1",
      "9:expect:state:stoneY<3",
      "12:expect:state:hermitState==0",
      "12:expect:state:hermitToChamber<1",
      "12:expect:state:hermitSees==0",
      "12.05:stand:sight",
      shot(13.2, 4, "greeting.png"),
      "14:expect:state:hermitState==1",
      "14:expect:state:hermitSees==1",
      "14:expect:state:hermitToExplorer<3.5",
      "14:expect:state:greetings==1",
      "14.1:stand:start",
      "17:expect:state:hermitState==0",
      "17:expect:state:hermitToChamber<1",
      "17.02:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  expect(run.hashes[0], "two runs end on one hash").toBe(run.hashes[1]!);
  for (const png of ["mouth.png", "arch.png", "chamber.png", "blowhole.png", "greeting.png"]) {
    run.frame(png, () => expect(run.png(png).width, `${png} is drawn`).toBe(1280));
  }
}, LONG);
