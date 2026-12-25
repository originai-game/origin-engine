import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("debris", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/debris-stone;2.0:screenshot:stone.png;2.4:screenshot:stone-2.png;3.4:quit" }); });
