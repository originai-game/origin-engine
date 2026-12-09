import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { drawn, type DrawnDump } from "./support.ts";

interface UiDump {
  elements: { text?: string }[];
}

const ALWAYS = ["entity:knight:og.Health.value>=0", "state:introTime<=5.5"];

describe("the opening", () => {
  test("the intro sweeps the courtyard under its captions, then the revenant wakes to the music", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the intro hands over the duel", "the revenant roars", "the camera cuts to the roar", "the music keeps the beat"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: [
        "0.05:show:playing",
        // Held while the camera sweeps: neither fighter moves.
        "1.00:key_down:KeyW",
        "1.50:key_up:KeyW",
        "1.60:expect:state:introDone==0",
        "1.60:expect:state:heroZ==3.2",
        "1.60:dump_ui:first.json",
        "1.60:dump_drawn:sweep.json",
        "1.60:screenshot:sweep.png",
        "4.00:dump_ui:second.json",
        "5.40:expect:state:introDone==1",
        "6.00:expect:state:liveShot==cam/roar",
        "6.00:dump_drawn:roar.json",
        "6.00:screenshot:roar.png",
        "7.50:expect:state:musicBar>=2",
        "7.50:listen:courtyard.wav:2",
        "7.60:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const first = run.json<UiDump>("first.json").elements.map((e) => e.text ?? "");
    const second = run.json<UiDump>("second.json").elements.map((e) => e.text ?? "");
    expect(first, "the first caption").toContain("The Ash Gate is sealed, and its warden does not sleep.");
    expect(first).toContain("The Keep");
    expect(second, "the second caption").toContain("Break the revenant, and the gate is yours.");
    const heard = run.wav("courtyard.wav");
    expect(heard.frames, "two seconds heard").toBe(heard.rate * 2);
    expect(heard.rms, "music, fire and wind are heard").toBeGreaterThan(0.02);
    expect(heard.peak, "and nothing clips").toBeLessThan(1);
    run.frame(["sweep.png", "roar.png"], () => {
      // The sweep looks over the courtyard from high; the roar's close shot is on the revenant.
      for (const file of ["sweep.png", "roar.png"]) {
        const { width, height } = run.pixels(file);
        expect(width).toBeGreaterThan(height);
      }
      const sweep = drawn(run.json<DrawnDump>("sweep.json"));
      expect(sweep, "the sweep shows the courtyard").toContain("courtyard-floor");
      expect(sweep, "and the Ash Gate").toContain("ash-gate-arch");
      expect(drawn(run.json<DrawnDump>("roar.json")), "the roar's shot draws the revenant").toContain("revenant-0");
    });
  });
});
