import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("seek", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/seek-drain:base/seek-loot;2.3:screenshot:seek-1.png;2.7:screenshot:seek-2.png;3.4:quit" }); });
