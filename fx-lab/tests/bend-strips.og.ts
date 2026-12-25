import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("bend-strips", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/bend-trail:base/bend-beam;1.9:screenshot:bend-1.png;2.1:screenshot:bend-2.png;2.2:quit" }); });
