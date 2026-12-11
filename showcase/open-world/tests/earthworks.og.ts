// The island's earthworks as `og test` plays them: holding use on the barrow
// digs it (og.terrain.edit lowers the ground and paints it earth), the
// cairn's instance set is freed, the capstone settles in the pit, the collider
// follows and the explorer walks down to the torc; kindling the hearth shrine
// opens its court (og.terrain.stamp) round the explorer, and leaving its ward
// closes it (og.terrain.unstamp) to the very heights it had, the pit kept;
// rain wets the earth layer (og.terrain.setLayer, read back by
// og.terrain.layer) and it dries as the rain stops. Two runs end on one hash.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

// The explorer's stands are the game's (src/stands.ts): by the barrow facing it, where it starts (sprinting on crosses
// the ember's cache to the hearth shrine) and in the hearth shrine's ward.
// The earth layer's roughness dry (as the terrain file gives it) and wet (src/earthworks.ts).
const DRY = 0.95;
const WET = 0.3;

test("the barrow is dug, cleared and keeps its pit; the court opens and closes to its heights", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "the explorer digs up the barrow",
      "the cairn over the barrow is taken down",
      "the barrow's pit is dug and bare",
      "the explorer gathers a relic",
      "a kindled wayshrine's court opens round the explorer",
      "the barrow",
      "rain wets the island's earth",
    ],
    invariants: ["state:earthRoughness>0", "state:courtOpens<=2", "state:cairnStones<=6", "state:capstoneRest>-0.2"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0.05:show:playing",
      "0.1:stand:barrow",
      "0.6:expect:state:barrowFocus==1",
      "0.6:expect:state:dug==0",
      "0.6:expect:state:cairnStones==6",
      "0.6:expect:state:pitLayer==0",
      "0.6:expect:state:capstoneFall<0.05",
      "0.7:key_down:KeyE", // a 50-tick hold
      "1.7:key_up:KeyE",
      "1.8:expect:state:dug==1",
      "1.8:expect:state:cairnStones==0",
      // The pit: over a metre deep, bare earth, the capstone fallen into it, the collider at its floor.
      "2.5:expect:state:pitDepth>1",
      "2.5:expect:state:pitLayer==2",
      "2.5:expect:state:capstoneFall>0.6",
      "2.5:expect:state:capstoneRest>0",
      "2.5:expect:state:capstoneRest<0.45",
      "2.5:expect:state:colliderGap>-0.05",
      "2.5:expect:state:colliderGap<0.05",
      // Down into the pit to the torc.
      "2.6:key_down:KeyW",
      "3.0:key_up:KeyW",
      "3.6:expect:state:torc==0",
      "3.6:expect:state:relics==1",
      "3.6:expect:state:explorerDepth>0.4",
      "3.7:set:Vistas.index=12",
      "4.3:screenshot:barrow.png",
      "4.4:set:Vistas.index=-1",
      // Over the ember's cache to the hearth shrine, as tests/shrines.og.ts goes, and kindle it.
      "4.5:stand:start",
      "4.8:expect:state:courtOpen==0",
      "4.85:key_down:ShiftLeft",
      "4.85:key_down:KeyW",
      "5.8:key_up:KeyW",
      "5.8:key_up:ShiftLeft",
      "6.1:expect:state:atShrine==1",
      "6.15:key_down:KeyE",
      "7.1:key_up:KeyE",
      "7.3:expect:state:courtOpen==1",
      "7.3:expect:state:courtOpens==1",
      // The court sinks 0.35 m under the shrine's foot; the drop is read 2.8 m out, where the ground itself falls away some.
      "7.3:expect:state:courtDrop>0.1",
      // The kindling's close-up frames the shrine in its court.
      "7.9:screenshot:court.png",
      // Out of the ward: the court closes to the heights it had, and the unstamp replays the dig.
      "8.0:stand:barrow",
      "8.3:expect:state:courtOpen==0",
      "8.3:expect:state:courtCloses==1",
      "8.3:expect:state:courtDrop==0",
      "8.3:expect:state:pitDepth>1",
      "8.3:expect:state:pitLayer==2",
      // Once more over the dug island.
      "8.4:stand:ward",
      "8.7:expect:state:courtOpen==1",
      "8.7:expect:state:courtOpens==2",
      "8.8:stand:barrow",
      "9.1:expect:state:courtCloses==2",
      "9.1:expect:state:courtDrop==0",
      "9.1:expect:state:pitDepth>1",
      "9.1:expect:state:earthWet==0",
      `9.1:expect:state:earthRoughness==${DRY}`,
      "9.2:weather_next",
      "9.25:weather_next",
      "9.4:expect:state:weatherKind==rain",
      "9.4:expect:state:earthWet==1",
      `9.4:expect:state:earthRoughness==${WET}`,
      "9.5:set:Vistas.index=12",
      "10.1:screenshot:wet.png",
      "10.2:weather_next",
      "10.3:expect:state:earthWet==0",
      `10.3:expect:state:earthRoughness==${DRY}`,
      "10.4:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  expect(run.hashes[0], "two runs end on one hash").toBe(run.hashes[1]!);
  for (const png of ["barrow.png", "court.png", "wet.png"]) {
    run.frame(png, () => expect(run.png(png).width, `${png} is drawn`).toBe(1280));
  }
});
