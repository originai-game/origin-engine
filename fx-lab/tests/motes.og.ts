import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("motes", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:once:base/motes-4;1.5:screenshot:motes-4.png;1.6:quit" }); });
