import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("timed choice windows fall back to default branches and reach Ending I", async () => {
  const run = await runPlaytest({
    commands: [
      "0.1:kit_new",
      "4.6:expect:state:flow==1",
      "4.6:expect:state:node_gatehouse==1",
      "4.6:expect:state:trust==1",
      "4.6:expect:state:clue==0",
      "7.8:expect:state:ending_vigil==1",
      "10.8:expect:state:ended==1",
      "10.8:expect:state:endings_count>=1",
      "10.8:expect:state:shell_gallery==1",
      "10.9:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 30_000);

test("clue inspection, clue gating, QTE action, branch revisit, endings and determinism", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "0.1:kit_new",
      // Inspect wax seal during opening clip, then step into live courtyard scene
      "1.5:kit_inspect:seal",
      "2.0:expect:state:clue==1",
      "2.0:expect:state:trust==1",
      "2.0:expect:state:window==1",
      "2.0:kit_leave",
      "2.2:kit_skip",
      // In courtyard with clue: clue-gated choice (confront) is enabled -> Ending III
      "3.1:expect:state:node_courtyard==1",
      "3.1:expect:state:left==1",
      "3.1:expect:state:confront_enabled==1",
      "3.1:expect:state:qte_active==1",
      "3.1:kit_choose:2",
      "3.3:kit_skip",
      "3.8:expect:state:ending_truth==1",
      "3.8:expect:state:trust==3",
      "3.8:expect:state:clue==1",
      "3.9:kit_skip",
      "4.1:expect:state:endings_count==1",
      // Revisit opening via shell flow chart checkpoint (restores initial vars, keeps unlocks)
      "4.2:kit_jump:opening",
      "4.7:expect:state:node_opening==1",
      "4.7:expect:state:clue==0",
      "4.7:expect:state:trust==0",
      "4.7:expect:state:seen_count>=3",
      // Without clue: take archway -> pass Space QTE -> Ending II (Beyond the Fog)
      "5.2:kit_choose:0",
      "5.4:kit_skip",
      "6.3:expect:state:node_gatehouse==1",
      "6.3:expect:state:clue==0",
      "6.3:expect:state:trust==1",
      "6.3:expect:state:qte_active==1",
      "6.4:key_down:Space",
      "6.5:key_up:Space",
      "6.7:expect:state:qte_done==1",
      "6.7:expect:state:qte_perfect==1",
      "6.8:kit_skip",
      "7.3:expect:state:ending_escape==1",
      "7.3:expect:state:steady==1",
      "7.3:expect:state:trust==2",
      "7.3:expect:state:clue==0",
      "7.4:kit_skip",
      "7.6:expect:state:endings_count==2",
      // Revisit opening -> courtyard without clue: verify clue-gated choice is locked
      "7.7:kit_jump:opening",
      "8.7:kit_leave",
      "8.9:kit_skip",
      "9.8:expect:state:node_courtyard==1",
      "9.8:expect:state:clue==0",
      "9.8:expect:state:confront_enabled==0",
      "9.9:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
