import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("PanCamera pan/zoom, TableRow towers & upgrades, PathFollower creeps, Frost slow, splash, victory, reset and dual-run determinism", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "camera panned",
      "camera zoomed",
      "tower built",
      "tower upgraded",
      "wave called early",
      "wave started",
      "creep followed path",
      "frost slow applied",
      "splash damage landed",
      "creep defeated",
      "all waves cleared",
    ],
    commands: [
      "0.1:kit_new",
      // Verify PanCamera panning right then back left, plus zoom out then back in.
      "1.0:key_down:KeyD",
      "1.4:key_up:KeyD",
      "1.5:expect:state:camMoved==1",
      "1.5:key_down:KeyA",
      "1.9:key_up:KeyA",
      "2.0:key_down:KeyX",
      "2.3:key_up:KeyX",
      "2.4:expect:state:camZoomed==1",
      "2.4:key_down:KeyZ",
      "2.7:key_up:KeyZ",
      // Build Arrow Tower (50g) on pad-0, cycle to pad-1 (center-north) and build Frost Obelisk (65g), call Wave 1 early (+20g).
      "2.8:key_down:Digit1",
      "2.9:key_up:Digit1",
      "3.0:key_down:KeyE",
      "3.1:key_up:KeyE",
      "3.2:key_down:Digit3",
      "3.3:key_up:Digit3",
      "3.4:expect:state:towersBuilt==2",
      "3.4:expect:state:missingRows==0",
      "3.5:key_down:Space",
      "3.6:key_up:Space",
      // Mid-wave: cycle to pad-2 (center-south) and build Siege Mortar (75g) once kill bounty arrives, then upgrade pad-0 Arrow to Tier 2.
      "9.5:key_down:KeyE",
      "9.6:key_up:KeyE",
      "9.7:key_down:Digit2",
      "9.8:key_up:Digit2",
      "13.5:key_down:KeyQ",
      "13.6:key_up:KeyQ",
      "13.7:key_down:KeyQ",
      "13.8:key_up:KeyQ",
      "13.9:key_down:KeyU",
      "14.0:key_up:KeyU",
      // Call Wave 2 early once Wave 1 clears, build an extra Arrow Tower on pad-5, upgrade Mortar on pad-2.
      "17.0:key_down:Space",
      "17.1:key_up:Space",
      "20.0:key_down:KeyQ",
      "20.1:key_up:KeyQ",
      "20.2:key_down:Digit1",
      "20.3:key_up:Digit1",
      "24.0:key_down:KeyE",
      "24.1:key_up:KeyE",
      "24.2:key_down:KeyE",
      "24.3:key_up:KeyE",
      "24.4:key_down:KeyE",
      "24.5:key_up:KeyE",
      "24.6:key_down:KeyU",
      "24.7:key_up:KeyU",
      // Call Wave 3 early once Wave 2 clears and finish defense.
      "32.0:key_down:Space",
      "32.1:key_up:Space",
      "36.0:key_down:KeyQ",
      "36.1:key_up:KeyQ",
      "36.2:key_down:KeyU",
      "36.3:key_up:KeyU",
      "52.0:expect:state:creepPathed==1",
      "52.0:expect:state:towersBuilt>=3",
      "52.0:expect:state:upgrades>=1",
      "52.0:expect:state:kills>=14",
      "52.0:expect:state:chillApps>=1",
      "52.0:expect:state:splashHits>=1",
      "52.0:expect:state:keepHp>=1",
      "52.0:expect:state:ended==1",
      // Verify deterministic New Game reset restores clean initial state.
      "52.2:kit_new",
      "53.2:expect:state:gold==130",
      "53.2:expect:state:keepHp==8",
      "53.2:expect:state:wave==1",
      "53.2:expect:state:towersActive==0",
      "53.2:expect:state:kills==0",
      "53.2:expect:state:ended==0",
      "53.4:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 90_000);

test("undefended keep takes breach damage and routes to game-over", async () => {
  const run = await runPlaytest({
    require: ["wave started", "creep followed path", "keep breached", "citadel fell"],
    commands: [
      "0.1:kit_new",
      "1.0:key_down:Space",
      "1.1:key_up:Space",
      "20.0:expect:state:breaches>=4",
      "20.0:expect:state:keepHp==0",
      "20.0:expect:state:ended==2",
      "20.2:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 60_000);
