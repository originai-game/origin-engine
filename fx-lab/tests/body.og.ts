import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("body", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:row:base/body-burn:base/body-frost:base/body-charge:base/body-outline:base/body-cloak;2.1:screenshot:body-1.png;2.5:screenshot:body-2.png;3.4:quit" }); });
