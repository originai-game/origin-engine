import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("room-out", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:room:out:lamp;2.5:dust;3.3:screenshot:out-night.png;3.4:quit" }); });
