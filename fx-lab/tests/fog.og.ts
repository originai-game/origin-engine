import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("fog", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/fog-burst;2.2:screenshot:fog-1.png;2.6:screenshot:fog-2.png;3.4:quit" }); });
