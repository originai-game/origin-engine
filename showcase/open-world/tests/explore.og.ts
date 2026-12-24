import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { reasonOf, type DrawnDump } from "./drawn.ts";

interface UiDump {
  elements: { text?: string; path: string; kind: string; x: number; width: number }[];
}

describe("crossing the island", () => {
  test("the first key cap clears the stamina rail and the chart expands the task list", async () => {
    const run = await runPlaytest({
      size: "844x390",
      commands: "0:show:playing;0.5:dump_ui:walk.json;0.6:key_down:KeyM;0.7:key_up:KeyM;1:dump_ui:chart.json;1.1:quit",
    });
    const walk = run.json<UiDump>("walk.json").elements;
    const stamina = walk.find((e) => e.text === "Stamina")!;
    // The smallest group containing the portrait and stamina includes the full gauge, not just its label.
    const vitals = walk.filter((e) => stamina.path.startsWith(`${e.path}/`) &&
      walk.some((i) => i.kind === "image" && i.path.startsWith(`${e.path}/`)))
      .sort((a, b) => b.path.length - a.path.length)[0]!;
    const shift = walk.find((e) => e.text === "Shift")!;
    expect(vitals.x + vitals.width).toBeLessThan(shift.x);
    expect(walk.some((e) => e.text === "Explore the coastal grotto")).toBe(false);
    const chart = run.json<UiDump>("chart.json").elements;
    expect(chart.some((e) => e.text === "Explore the coastal grotto")).toBe(true);
    expect(chart.some((e) => e.text === "Stamina")).toBe(false);
  });

  test("sprints to the hearth, glides on the chase camera, and steps the weather into the sea gale", async () => {
    // The gale's gusts pass the camera one after another: its sound is read ten times a second.
    const heard = Array.from({ length: 20 }, (_, i) => ({ at: (3.9 + i / 10).toFixed(1), file: `wind-${i}.json` }));
    const run = await runPlaytest({
      runs: 2,
      invariants: ["entity:explorer:og.Transform.position.y>-15", "state:stamina>=0", "state:stamina<=100"],
      require: ["a wayshrine is discovered", "lightning strikes the island"],
      commands: [
        "0.05:show:playing",
        "0.3:expect:state:grounded==1",
        "0.3:expect:state:liveShot==orbit",
        // Fair weather's breeze is a low murmur and no rain is heard.
        "0.3:expect:state:windBand<700",
        "0.3:expect:state:rainVolume==0",
        // A ground ray hitting the parent capsule releases the idle foot every other tick.
        "0.3:get:explorer/RightFoot.og.FootLock.locked:plant.json",
        "0.32:get:explorer/RightFoot.og.FootLock.locked:hold.json",
        "0.35:key_down:ShiftLeft",
        "0.35:key_down:KeyW",
        "2.0:key_up:KeyW",
        "2.0:key_up:ShiftLeft",
        "2.1:expect:state:discoveredCount==1",
        // Jump and hold Space past the apex: the glider opens and the brain cuts to the chase camera.
        "2.2:key_down:Space",
        "2.95:expect:state:gliding==1",
        "3.0:expect:state:liveShot==glide",
        "3.0:screenshot:glide.png",
        "3.0:dump_drawn:glide-drawn.json",
        "3.05:key_up:Space",
        "3.15:dump_ui:hud.json",
        "3.15:expect:state:gliding==1",
        "3.2:key_down:Space",
        "3.3:key_down:KeyR",
        "3.33:expect:state:gliding==0",
        "3.33:expect:state:grounded==0",
        "3.34:key_up:KeyR",
        "3.35:key_up:Space",
        "3.4:key_down:Space",
        "3.4:key_down:KeyR",
        "3.44:key_up:KeyR",
        "3.45:expect:state:gliding==1",
        "3.5:key_up:Space",
        // Continue from rain through fog, storm and the island's own gale.
        ...[3.5, 3.6, 3.7].flatMap((t) => [`${t}:key_down:KeyR`, `${t + 0.04}:key_up:KeyR`]),
        "3.8:expect:state:weatherKind==gale",
        "3.8:expect:state:galeDrawn==1",
        "3.8:expect:state:rainVolume>0",
        ...heard.map(({ at, file }) => `${at}:get:air/wind.og.AudioSource.volume:${file}`),
        "6.0:expect:state:strikes>=1",
        "6.1:quit",
      ].join(";"),
    });

    const ui = run.json<UiDump>("hud.json");
    expect(run.quit).toBe(true);
    expect(run.json<{ value: boolean }>("plant.json").value).toBe(true);
    expect(run.json<{ value: boolean }>("hold.json").value).toBe(true);
    expect(run.hashes[0], "crossing the island replays to the same world").toBe(run.hashes[1]);
    const levels = heard.map(({ file }) => run.json<{ value: number }>(file).value);
    expect(Math.max(...levels), "a gust of the gale is loud").toBeGreaterThan(1.2);
    expect(Math.min(...levels), "between gusts the gale drops").toBeLessThan(0.95);
    expect(ui.elements.some((e) => (e.text ?? "").includes("Gliding")), "the HUD marks the glide").toBe(true);
    expect(ui.elements.some((e) => (e.text ?? "").includes("1 / 3")), "the HUD counts the found shrine").toBe(true);
    run.frame("glide.png", () => {
      // Gliding over the island: the island is drawn below.
      expect(reasonOf(run.json<DrawnDump>("glide-drawn.json"), "island"), "the island is drawn under the glider").toBe("drawn");
    });
  });

  test("each step sounds the supporting surface, including floors above and below terrain", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:stepsUnheard==0"],
      commands: [
        "0.05:show:playing",
        // The island's rock is its steep slopes: the first stride from its stand still falls on it.
        "0.3:stand:rock",
        "0.5:key_down:KeyW",
        "0.95:expect:state:stepSurface==rock",
        "0.95:key_up:KeyW",
        "1.7:stand:sand",
        "1.9:key_down:KeyW",
        "2.9:expect:state:stepSurface==sand",
        "2.9:expect:state:stepDust>=1",
        "2.9:expect:state:stepSprays==0",
        "2.9:key_up:KeyW",
        "3.0:stand:grass",
        "3.2:key_down:KeyW",
        "4.6:expect:state:stepSurface==grass",
        // A stride is 2 m at a walk: 2.8 steps a second.
        "4.6:expect:state:steps>=7",
        "4.6:expect:state:steps<=10",
        "4.6:key_up:KeyW",
        "4.8:stand:hall",
        "5.3:key_down:KeyS",
        "5.85:key_up:KeyS",
        "5.9:expect:state:stepSurface==boards",
        "6:stand:sight",
        "6.4:key_down:KeyW",
        "7.1:key_up:KeyW",
        "7.2:expect:state:stepSurface==rock",
        "7.3:quit",
      ].join(";"),
    });
    expect(run.quit).toBe(true);
    expect(run.hashes[0], "the takes each step plays replay the same").toBe(run.hashes[1]);
  });
});
