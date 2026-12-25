import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("gap", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/gap-wall:base/gap-dome:base/gap-beam;2.0:screenshot:gap-1.png;2.3:screenshot:gap-2.png;2.4:quit" }); });
