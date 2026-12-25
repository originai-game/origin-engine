import { test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("hits-near", async () => { await runPlaytest({ size: "1280x720", commands: "0.05:crowd:base/hit:20:5.5;1.76:screenshot:hits-1.png;1.90:screenshot:hits-2.png;2.0:quit" }); });
