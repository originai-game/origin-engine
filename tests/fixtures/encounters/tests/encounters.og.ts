import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

for (const [mode, also] of [
  ["yard", "expect:state:goal==1"],
  ["crypt", "expect:state:quest==completed"],
  ["escort", "expect:state:goal==1"],
] as const) {
  test(`${mode} is played to its end and won, to one hash each time`, async () => {
    const run = await runPlaytest({ runs: 2, commands: `begin:${mode};play:fight;expect:state:won==true;${also};quit` });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[1], "two runs end on one hash").toBe(run.hashes[0]);
  }, 180_000);
}
