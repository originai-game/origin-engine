// A single native host for successive cooked previews. Each revision owns a
// fresh world: loaded sheets, emitters and GPU trails must not cross edits.
import { createInterface } from "node:readline";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { native } from "./index.ts";
import { run } from "./run.ts";

type Command = [string, ...string[]];
type Plan = {
  size: [number, number]; setup: Command[]; repeat: Command; clear: Command; duration: number;
  out: string; ticks: number[] | null; contentHash: string;
};
let active: AbortController | undefined;
let previous = Promise.resolve();
let revision = 0;
native().og_node_resident(true);
for await (const line of createInterface({ input: process.stdin })) {
  active?.abort();
  await previous;
  const plan: Plan = JSON.parse(line);
  active = new AbortController();
  const { signal } = active;
  revision++;
  const interval = plan.duration + 12;
  const identity = { revision, contentHash: plan.contentHash };
  const dir = join(plan.out, `live-${process.pid}-${revision}`);
  if (plan.ticks) mkdirSync(dir, { recursive: true });
  let last = -1;
  previous = run([...process.argv.slice(2), "--size", plan.size.join("x")], {
    stdout: process.stderr, stderr: process.stderr,
  }, {
    signal,
    beforeFrame(engine, tick) {
      if (last === tick) return;
      last = tick;
      function issue([action, ...args]: Command) {
        const result = engine.command(action, args);
        if (!result.ok) throw new Error(`${action}: ${result.reason}`);
      }
      if (tick === 0) plan.setup.forEach(issue);
      if (tick % interval === 0) issue(plan.repeat);
      if (plan.ticks?.includes(tick)) {
        const frame = engine.probe.capture(...plan.size) as { png: string } | null;
        if (!frame?.png) throw new Error(`capture failed at tick ${tick}`);
        const png = join(dir, `${tick}.png`);
        writeFileSync(png, Uint8Array.from(atob(frame.png), c => c.charCodeAt(0)));
        console.log(JSON.stringify({ event: "frame", ...identity, tick, png }));
      }
      if (tick % interval === plan.duration) issue(plan.clear);
    },
    ready(port, renderer) {
      console.log(JSON.stringify({ event: "ready", ...identity, port, renderer, interval }));
    },
  }).then(code => { if (!signal.aborted) process.exit(code); }).catch(error => {
    console.error(error);
    process.exit(1);
  });
}
active?.abort();
await previous;
