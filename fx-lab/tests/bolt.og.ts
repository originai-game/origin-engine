import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("bolt", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/bolt:base/tether;1.85:screenshot:bolt-1.png;2.0:screenshot:bolt-2.png;2.2:quit" }); });
