import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("room-in", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:room:in:sun;2.5:dust;3.3:screenshot:in-day.png;3.4:quit" }); });
