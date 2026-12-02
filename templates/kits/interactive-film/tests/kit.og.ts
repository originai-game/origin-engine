import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { kitForm } from "../src/kit-config.ts";

test("timed choice windows, animated lantern-orb, form camera framing, and default Ending I", async () => {
  const cameraCheck =
    kitForm === "2d"
      ? "10.1:expect:state:camera_ortho==1"
      : kitForm === "2.5d"
        ? "10.1:expect:state:camera_y_cm>=300"
        : "10.1:expect:state:camera_y_cm<=220";
  const run = await runPlaytest({
    commands: [
      "0.1:kit_new",
      // Opening plays ~0.92s..9.32s (natural timeout at 8.4s cut) -> default 'stay' enters gatehouse (trust=1)
      "10.1:expect:state:flow==1",
      "10.1:expect:state:node_gatehouse==1",
      "10.1:expect:state:trust==1",
      "10.1:expect:state:clue==0",
      // Lantern orb animates above base Y (1320mm) near sine peak (~0.75s into gatehouse)
      "10.1:expect:state:orb_y_mm>=1365",
      cameraCheck,
      // Later in gatehouse (~2.15s in): choice window is open, orb animates below base Y near trough
      "11.5:expect:state:window==1",
      "11.5:expect:state:parley_enabled==0",
      "11.5:expect:state:qte_active==1",
      "11.5:expect:state:orb_y_mm<=1280",
      // Cut gatehouse with no choice selected -> takes #default 'hesitate' -> Ending I (vigil scene)
      "11.6:kit_skip",
      "12.0:expect:state:ending_vigil==1",
      // Finish Ending I -> opens gallery
      "12.1:kit_skip",
      "12.4:expect:state:ended==1",
      "12.4:expect:state:endings_count>=1",
      "12.4:expect:state:shell_gallery==1",
      "12.5:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 120_000);

test("clue inspect, trust/steady gating, QTE grade, all 3 endings, and branch revisit", async () => {
  const run = await runPlaytest({
    commands: [
      "0.1:kit_new",
      // Act I: inspect wax seal during opening footage -> clue=1, trust=1, toast shown
      "1.5:kit_inspect:seal",
      "1.7:expect:state:clue==1",
      "1.7:expect:state:trust==1",
      "1.7:expect:state:toast_active==1",
      // Skip to flow.open (1.6s) -> choose stay (0, trust -> 2) -> cut to gatehouse
      "1.8:kit_skip",
      "2.0:expect:state:window==1",
      "2.0:kit_choose:0",
      "2.1:kit_skip",
      // Act II-A (gatehouse) with trust=2, clue=1: trust-gated 'parley' is UNLOCKED -> Ending III
      "2.4:expect:state:node_gatehouse==1",
      "2.4:expect:state:trust==2",
      "2.4:kit_skip",
      "2.6:expect:state:parley_enabled==1",
      "2.6:kit_choose:2",
      "2.7:kit_skip",
      "3.0:expect:state:ending_truth==1",
      "3.0:expect:state:trust==3",
      "3.0:expect:state:clue==1",
      "3.1:kit_skip",
      "3.4:expect:state:endings_count==1",
      // Revisit opening via shell flow chart checkpoint (restores vars, preserves unlocks)
      "3.5:kit_jump:opening",
      "3.8:expect:state:node_opening==1",
      "3.8:expect:state:clue==0",
      "3.8:expect:state:trust==0",
      "3.8:expect:state:steady==0",
      "3.8:expect:state:seen_count>=3",
      // Without clue: stay -> gatehouse (trust=1) -> parley LOCKED; pass Space QTE -> Ending II (steady && trust>=2)
      "3.9:kit_skip",
      "4.1:kit_choose:0",
      "4.2:kit_skip",
      "4.5:expect:state:node_gatehouse==1",
      "4.5:expect:state:trust==1",
      "4.5:kit_skip",
      "4.7:expect:state:parley_enabled==0",
      "4.7:expect:state:qte_active==1",
      "4.8:key_down:Space",
      "4.9:key_up:Space",
      "5.1:expect:state:qte_done==1",
      "5.1:expect:state:qte_perfect==1",
      "5.1:expect:state:toast_active==1",
      "5.2:kit_skip",
      "5.5:expect:state:ending_escape==1",
      "5.5:expect:state:steady==1",
      "5.5:expect:state:trust==2",
      "5.5:expect:state:clue==0",
      "5.6:kit_skip",
      "5.9:expect:state:endings_count==2",
      // Revisit opening -> courtyard without clue: confront LOCKED; pass Space QTE -> Ending I (steady && trust>=1)
      "6.0:kit_jump:opening",
      "6.3:kit_skip",
      "6.5:kit_leave",
      "6.6:kit_skip",
      "6.9:expect:state:node_courtyard==1",
      "6.9:expect:state:left==1",
      "6.9:kit_skip",
      "7.1:expect:state:clue==0",
      "7.1:expect:state:confront_enabled==0",
      "7.1:expect:state:qte_active==1",
      "7.2:key_down:Space",
      "7.3:key_up:Space",
      "7.5:expect:state:qte_done==1",
      "7.6:kit_skip",
      "7.9:expect:state:ending_vigil==1",
      "7.9:expect:state:steady==1",
      "7.9:expect:state:trust==1",
      "8.0:kit_skip",
      "8.3:expect:state:endings_count==3",
      // Revisit opening -> courtyard -> inspect plinth live + QTE intercept -> Ending III via resolve_courtyard
      "8.4:kit_jump:opening",
      "8.7:kit_skip",
      "8.9:kit_leave",
      "9.0:kit_skip",
      "9.3:expect:state:node_courtyard==1",
      "9.8:kit_inspect:plinth",
      "10.0:expect:state:clue==1",
      "10.0:expect:state:trust==1",
      "10.0:expect:state:toast_active==1",
      "10.1:kit_skip",
      "10.3:key_down:Space",
      "10.4:key_up:Space",
      "10.6:expect:state:qte_done==1",
      "10.7:kit_skip",
      "11.0:expect:state:ending_truth==1",
      "11.0:expect:state:steady==1",
      "11.0:expect:state:trust==2",
      // Revisit opening -> inspect seal -> leave -> courtyard: clue+trust unlocks 'confront' on entry
      "11.1:kit_jump:opening",
      "11.6:kit_inspect:seal",
      "11.7:kit_skip",
      "11.9:kit_leave",
      "12.0:kit_skip",
      "12.3:expect:state:node_courtyard==1",
      "12.3:kit_skip",
      "12.5:expect:state:clue==1",
      "12.5:expect:state:trust==1",
      "12.5:expect:state:confront_enabled==1",
      "12.6:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 120_000);

test("dual-run determinism across clue inspect, QTE, orb animation, and ending", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "0.1:kit_new",
      "1.5:kit_inspect:seal",
      "1.7:expect:state:clue==1",
      "1.7:expect:state:trust==1",
      "1.8:kit_skip",
      "2.0:kit_choose:0",
      "2.1:kit_skip",
      "2.5:expect:state:node_gatehouse==1",
      "2.5:expect:state:parley_enabled==0",
      "2.5:kit_skip",
      "2.7:expect:state:parley_enabled==1",
      "2.7:expect:state:qte_active==1",
      "2.8:key_down:Space",
      "2.9:key_up:Space",
      "3.1:expect:state:qte_done==1",
      "3.1:expect:state:qte_perfect==1",
      "3.2:kit_skip",
      "3.6:expect:state:ending_truth==1",
      "3.6:expect:state:steady==1",
      "3.6:expect:state:trust==3",
      "3.7:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 120_000);
