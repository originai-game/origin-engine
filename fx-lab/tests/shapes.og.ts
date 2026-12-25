import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("shapes", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/shape-spikes:base/shape-slash:base/shape-comet;1.9:screenshot:shape-1.png;2.1:screenshot:shape-2.png;2.2:quit" }); });
