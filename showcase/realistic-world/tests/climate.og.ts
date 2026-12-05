// The day passes, the weather moves on, and the quality presets apply.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface Get<T> { value: T }
const SLOW = 900_000;

test("the clock runs and T steps it on", async () => {
  // Facts are read through the game's own facts in the probe state; the
  // clock is og.atmosphere.timeOfDay, which DayNight's start and speed set.
  const run = await runPlaytest({
    commands: "0:hour:10;0.5:get:og.DayNight:a.json;1:key_down:KeyT;1.1:key_up:KeyT;1.5:get:og.DayNight:b.json;1.6:quit",
  });
  const a = run.json<Get<{ start: number; speed: number }>>("a.json").value;
  const b = run.json<Get<{ start: number; speed: number }>>("b.json").value;
  expect(a.speed, "a day passes in 24 minutes").toBeCloseTo(1 / 60, 6);
  expect(Math.abs(b.start - a.start - 1.5), "T passes an hour and a half").toBeLessThan(0.01);
}, SLOW);

test("the weather turns to a storm and R moves it on", async () => {
  const run = await runPlaytest({
    commands: "0:weather:storm;2:get:og.Weather:storm.json;2.1:key_down:KeyR;2.2:key_up:KeyR;2.5:get:og.Weather:next.json;2.6:quit",
  });
  const storm = run.json<Get<{ drawnKind: string; drawnPrecipitation: number; drawnLightning: number }>>("storm.json").value;
  expect(storm.drawnKind).toBe("storm");
  expect(storm.drawnPrecipitation, "a storm rains").toBeGreaterThan(1);
  expect(run.json<Get<{ kind: string }>>("next.json").value.kind, "R draws the round's next spell").not.toBe("storm");
}, SLOW);

test("each quality preset applies", async () => {
  const run = await runPlaytest({
    commands: "0.2:quality:low;0.3:get:og.RenderSettings:low.json;0.4:quality:high;0.5:get:og.RenderSettings:high.json;0.6:key_down:KeyG;0.7:key_up:KeyG;0.8:get:og.RenderSettings.quality:g.json;0.9:quit",
  });
  const low = run.json<Get<{ quality: string; shadowCascades: number }>>("low.json").value;
  const high = run.json<Get<{ quality: string; shadowCascades: number }>>("high.json").value;
  expect(low.quality).toBe("low");
  expect(high.quality).toBe("high");
  expect(high.shadowCascades, "high draws finer shadows than low").toBeGreaterThan(low.shadowCascades);
  expect(run.json<Get<string>>("g.json").value, "G steps from high round to low").toBe("low");
}, SLOW);
