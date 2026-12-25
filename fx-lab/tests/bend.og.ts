import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("bend", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/bend-haze:base/bend-ring:base/bend-shell;1.9:screenshot:bend-1.png;2.1:screenshot:bend-2.png;2.2:quit" }); });
