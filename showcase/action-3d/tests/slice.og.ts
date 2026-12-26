// The complete Ashfall Keep vertical slice at 1280x720: title screen, opening
// courtyard sweep and boss roar, live combat with kindled blade and combos,
// slow-motion finisher, raised portcullis with the knight's cheer, crossing the
// Ash Gate into the outer causeway, and restarting cleanly via #again.
import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline, type At } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { drawn, tap, type DrawnDump } from "./support.ts";

const ALWAYS = ["entity:knight:og.Transform.position.y>-1", "entity:knight:og.Health.value>=0", "state:foeHp>=0"];
const LONG = 1_800_000;

function combos(...starts: number[]): At[] {
  const steps: At[] = [];
  for (const base of starts) {
    for (const [dt, key] of [[0, "KeyJ"], [0.45, "KeyJ"], [1.05, "KeyK"]] as const) {
      steps.push([base + dt, `key_down:${key}`], [base + dt + 0.08, `key_up:${key}`]);
    }
  }
  return steps;
}

describe("Ashfall Keep vertical slice", () => {
  test("title, intro sweep, boss roar, combat, finisher, open gate, causeway, and restart", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "1280x720",
      invariants: ALWAYS,
      require: [
        "the intro hands over the duel",
        "the revenant roars",
        "the camera cuts to the roar",
        "the knight kindles his blade",
        "the revenant takes damage",
        "the revenant dies",
        "the finisher shot goes live",
        "the knight cheers",
        "the knight passes the Ash Gate",
      ],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: timeline([
        // 1. Title screen -> start new game.
        [0.10, "screenshot:title.png"],
        [0.15, "ui:activate:#newgame"],
        // 2. Opening courtyard sweep -> boss roar.
        [3.60, "dump_drawn:sweep.json"],
        [3.60, "screenshot:sweep.png"],
        [5.60, "expect:state:introDone==1"],
        [6.10, "expect:state:liveShot==cam/roar"],
        [6.10, "screenshot:roar.png"],
        // 3. Duel: kindle the blade, close in, and trade blows into a finisher.
        ...tap(7.4, "KeyG"),
        ...combos(7.6, 10.0),
        [8.60, "screenshot:combat.png"],
        [12.00, "expect:state:liveShot==cam/finisher"],
        [12.00, "expect:state:timeScale<1"],
        [12.00, "screenshot:finisher.png"],
        // 4. Slow motion ends, portcullis rises, and the knight cheers sword in hand.
        [15.50, "expect:state:victoryStage==2"],
        [15.50, "dump_drawn:gate.json"],
        [15.50, "screenshot:gate.png"],
        // 5. Cross the open Ash Gate into the inner causeway.
        [15.70, "teleport:knight:0,0.02,-6"],
        [15.70, "set:knight.Hero.facing=3.1416"],
        [15.70, "set:knight.og.OrbitCamera.azimuth=0"],
        [15.80, "key_down:KeyW"],
        [17.60, "key_up:KeyW"],
        [17.80, "expect:state:victoryStage==3"],
        [17.80, "expect:state:scene==base/scenes/gate"],
        [17.80, "screenshot:beyond.png"],
        // 6. Restart cleanly via #again.
        [18.00, "ui:activate:#again"],
        [18.40, "expect:state:victoryStage==0"],
        [18.40, "expect:state:foeHp==120"],
        [18.40, "expect:state:heroHp==150"],
        [18.50, "quit"],
      ]),
    });
    expect(run.quit, "the slice reached quit").toBe(true);
    expect(run.hashes[0], "the vertical slice replays to the same world").toBe(run.hashes[1]);
    run.frame(["title.png", "sweep.png", "roar.png", "combat.png", "finisher.png", "gate.png", "beyond.png"], () => {
      for (const file of ["title.png", "sweep.png", "roar.png", "combat.png", "finisher.png", "gate.png", "beyond.png"]) {
        const { width, height } = run.pixels(file);
        expect(width).toBe(1280);
        expect(height).toBe(720);
      }
      const sweep = drawn(run.json<DrawnDump>("sweep.json"));
      expect(sweep, "sweep draws the Ash Gate").toContain("ash-gate-arch");
      expect(sweep, "sweep draws the distant keep spire").toContain("keep-spire");
      const gate = drawn(run.json<DrawnDump>("gate.json"));
      expect(gate, "gate shot draws the knight").toContain("knight");
      expect(gate, "gate shot draws the sword").toContain("knight/sword");
      expect(gate, "gate shot draws the Ash Gate").toContain("ash-gate-arch");
    });
  }, LONG);
});
