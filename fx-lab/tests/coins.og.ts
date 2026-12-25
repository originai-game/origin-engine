import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("coins", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/debris-coins;2.0:screenshot:coins.png;2.6:screenshot:coins-2.png;3.4:quit" }); });
