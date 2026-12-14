// New cooked assets need a clean world. Warm edits apply a stage command,
// keeping the camera, probe connection and compiled GPU pipelines.
import { createInterface } from "node:readline";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { native } from "./index.ts";
import { run } from "./run.ts";

type Command = [string, ...string[]];
type Plan = {
  size: [number, number]; setup: Command[]; apply: Command; warm: boolean;
  cycle?: { clear: Command; duration: number };
  out: string; ticks: number[] | null; contentHash: string; events: { name: string; tick: number }[];
};
let active: AbortController | undefined;
let previous = Promise.resolve();
let revision = 0;
let current: Plan | undefined;
native().og_node_resident(true);
for await (const line of createInterface({ input: process.stdin })) {
  const next: Plan = JSON.parse(line);
  const warm = next.warm && current?.contentHash === next.contentHash;
  current = next;
  if (warm) continue;
  active?.abort();
  await previous;
  active = new AbortController();
  const { signal } = active;
  let plan: Plan | undefined;
  let start = 0;
  let ready = false;
  let dir = "";
  let last = -1;
  previous = run([...process.argv.slice(2), "--size", next.size.join("x")], {
    stdout: process.stderr, stderr: process.stderr,
  }, {
    signal,
    beforeFrame(engine, worldTick) {
      if (last === worldTick && plan === current) return;
      last = worldTick;
      if (plan !== current) {
        plan = current!;
        start = worldTick;
        ready = false;
        revision++;
        dir = join(plan.out, `live-${process.pid}-${revision}`);
        if (plan.ticks) mkdirSync(dir, { recursive: true });
      }
      if (!plan) return;
      const tick = worldTick - start;
      const cycle = plan.cycle;
      function issue([action, ...args]: Command) {
        const result = engine.command(action, args);
        if (!result.ok) throw new Error(`${action}: ${result.reason}`);
      }
      if (worldTick === 0) plan.setup.forEach(issue);
      if (tick === 0 || (cycle && tick % (cycle.duration + 12) === 0)) issue(plan.apply);
      if (plan.ticks?.includes(tick)) {
        const frame = engine.probe.capture(...plan.size) as { png: string; tick: number } | null;
        if (!frame?.png || frame.tick !== worldTick) throw new Error(`capture at ${worldTick} returned tick ${frame?.tick}`);
        const png = join(dir, `${tick}.png`);
        writeFileSync(png, Uint8Array.from(atob(frame.png), c => c.charCodeAt(0)));
        console.log(JSON.stringify({ event: "frame", revision, contentHash: plan.contentHash, tick, worldTick, png }));
      }
      if (cycle && tick % (cycle.duration + 12) === cycle.duration) issue(cycle.clear);
    },
    onRendered(port, renderer) {
      if (ready || !plan) return;
      ready = true;
      console.log(JSON.stringify({ event: "ready", revision, pid: process.pid, contentHash: plan.contentHash, port, renderer, interval: plan.cycle && plan.cycle.duration + 12, startTick: start, events: plan.events }));
    },
  }).then(code => { if (!signal.aborted) process.exit(code); }).catch(error => {
    console.error(error);
    process.exit(1);
  });
}
active?.abort();
await previous;
