import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("push", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/push-blast;0.4:screenshot:push-1.png;0.8:screenshot:push-2.png;3.4:quit" }); });
