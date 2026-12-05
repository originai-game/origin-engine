// The frame budget on the release baseline (an NVIDIA L4 at 1280x720, the
// medium preset): the coast at evening, the widest view the island has,
// with the sea, the forests and the clouds all in it.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

const SLOW = 900_000;

test("the coast holds its frame budget", async () => {
  const run = await runPlaytest({
    size: "1280x720",
    commands: "0:spot:coast;12:quit",
    budget: { frameMs: { p95: 16.7 } },
  });
  expect(run.quit).toBe(true);
}, SLOW);
