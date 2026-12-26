import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";
import { OPEN, drawn, type DrawnDump } from "./support.ts";

interface UiDump {
  elements: { text?: string; kind?: string; width?: number; height?: number }[];
}

const ALWAYS = ["entity:knight:og.Transform.position.y>-1", "entity:knight:og.Health.value>=0"];

describe("checkpoints and new games", () => {
  test("a fallen knight rises again where the duel began, as often as he falls", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the knight falls", "the knight rises at the checkpoint"],
      commands: timeline([
        ...OPEN,
        [0.60, "expect:state:checkpointSaved==1"],
        [0.70, "key_down:KeyW"],
        [1.20, "key_up:KeyW"],
        [1.25, "expect:state:heroZ<2.5"],
        [1.30, "kill:knight"],
        [1.60, "expect:state:defeat==1"],
        [1.60, "dump_ui:fallen.json"],
        [1.70, "key_down:KeyY"],
        [1.78, "key_up:KeyY"],
        [2.00, "expect:state:defeat==0"],
        [2.00, "expect:state:heroHp==150"],
        [2.00, "expect:state:retries==1"],
        [2.00, "expect:state:heroZ>3.1"],
        [2.00, "dump_ui:risen.json"],
        // He falls a second time and rises at the same checkpoint.
        [2.10, "key_down:KeyW"],
        [2.60, "key_up:KeyW"],
        [2.65, "expect:state:heroZ<2.5"],
        [2.70, "kill:knight"],
        [3.00, "expect:state:defeat==1"],
        // This time he hears it to its end; the first time he did not wait for it.
        [4.40, "dump_ui:told.json"],
        [4.50, "key_down:KeyY"],
        [4.58, "key_up:KeyY"],
        [4.80, "expect:state:defeat==0"],
        [4.80, "expect:state:heroHp==150"],
        [4.80, "expect:state:heroZ>3.1"],
        [4.80, "expect:state:checkpointSaved==1"],
        // Wait past the revenant's opening roar cut so cam/play frames the risen knight.
        [6.60, "dump_drawn:risen-drawn.json"],
        [6.60, "screenshot:risen.png"],
        [6.70, "quit"],
      ]),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const fallen = run.json<UiDump>("fallen.json").elements.map((e) => e.text ?? "");
    expect(fallen, "the defeat banner").toContain("FALLEN");
    expect(run.json<UiDump>("told.json").elements.map((e) => e.text ?? ""), "it ends with the offer to rise").toContain("Rise Again");
    // Risen, the defeat banner is gone and the knight stands in the shot.
    expect(run.json<UiDump>("risen.json").elements.map((e) => e.text ?? ""), "no defeat banner").not.toContain("FALLEN");
    run.frame("risen.png", () => {
      const { width, height } = run.pixels("risen.png");
      expect(width).toBeGreaterThan(height);
      expect(drawn(run.json<DrawnDump>("risen-drawn.json")), "the risen knight is drawn").toContain("knight");
    });
  });

  test("a new game is the world as it started, the second as the first", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the intro hands over the duel", "the knight sees the revenant"],
      // `newgame` restores before the next tick, so the new game's first tick is the one after the command.
      restart: { at: 3 + 1 / 60 },
      commands: timeline([
        ...OPEN,
        [0.60, "key_down:KeyJ"],
        [0.68, "key_up:KeyJ"],
        [1.00, "key_down:KeyS"],
        [2.00, "key_up:KeyS"],
        [3.00, "newgame"],
        [3.20, "expect:state:introDone==0"],
        [3.20, "expect:state:liveShot==cam/title"],
        [3.20, "dump_ui:title.json"],
        [3.20, "screenshot:title.png"],
        // The new game is played, the knight walks off, and a second new game puts him back.
        [3.30, "show:playing"],
        [3.55, "key_down:Enter"],
        [3.63, "key_up:Enter"],
        [3.80, "key_down:KeyW"],
        [4.30, "key_up:KeyW"],
        [4.40, "expect:state:introDone==1"],
        [4.40, "expect:state:heroZ<2.5"],
        [4.50, "newgame"],
        [4.70, "expect:state:introDone==0"],
        [4.70, "expect:state:heroZ==3.2"],
        [4.80, "quit"],
      ]),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.restart?.ok, run.restart?.first ?? "").toBe(true);
    // Back on the title, in the courtyard.
    const title = run.json<UiDump>("title.json").elements;
    expect(title.map((e) => e.text ?? ""), "the title's heading").toContain("Ashfall Keep");
    expect(title.map((e) => e.text ?? ""), "the title's menu").toContain("New Game");
    run.frame("title.png", () => {
      const { width, height } = run.pixels("title.png");
      expect(width).toBeGreaterThan(height);
    });
  });

  test("quitting a duel leaves the title in the courtyard as it was before it", async () => {
    const run = await runPlaytest({
      invariants: ALWAYS,
      commands: timeline([
        ...OPEN,
        [0.80, "key_down:KeyW"],
        [1.40, "key_up:KeyW"],
        [1.50, "expect:state:heroZ<2.5"],
        [1.60, "key_down:Escape"],
        [1.65, "key_up:Escape"],
        [2.00, "ui:activate:#quit"],
        [2.30, "expect:state:liveShot==cam/title"],
        [2.30, "expect:state:heroZ==3.2"],
        [2.30, "expect:state:introDone==0"],
        [2.40, "ui:activate:#newgame"],
        [3.00, "expect:state:liveShot!=cam/title"],
        [3.10, "quit"],
      ]),
    });
    expect(run.quit).toBe(true);
  });
});
