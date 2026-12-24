// A lockstep session between the native and the web host: one peer on the napi addon, the other on the wasm module,
// in one room of `og relay`, playing the rts-commands fixture (a game's own
// input shape, per-tick commands). Each peer is its own process
// (tests/support/net-peer.ts) carrying its room over a WebSocket, so both
// reach the relay the same way. They must start lockstep, see every order
// once, never desync and confirm one world, in lockstep and in rollback
// through latency, jitter and loss: the engine's simulation is the same
// bits on both hosts.
//
// The ways this could fail: a field encoded differently on the two hosts
// (the wire's packed inputs, a command record), a float the wasm rounds
// another way, a snapshot one host cannot restore (rollback's rewind), or
// og.Desync firing at the first hash. The node-and-node session is the
// control: it shows the harness itself plays one world.
//
// The web side needs a wasm module with this tree's exact build identity.
// Missing or stale compiled modules skip with their rebuild command.
import { expect, test } from "bun:test";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { ogBin } from "./support/og-bin.ts";
import { webBuildReason } from "./support/web-build.ts";

declare const Bun: {
  spawn(cmd: string[], o: { cwd: string; stdout: "pipe"; stderr: "pipe"; ipc?: (message: unknown, peer: { send(message: string): void }) => void }): {
    exited: Promise<number>;
    stdout: ReadableStream<Uint8Array>;
    stderr: ReadableStream<Uint8Array>;
    kill(): void;
  };
};

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
const repo = join(pkg, "..", "..");
const NO_WASM = await webBuildReason();

type Peer = {
  host: string;
  tick: number;
  confirmedHash: string | null;
  status: { running: boolean; peer: number; startTick: number | null; desync: number | null; rollbacks: number };
  facts: { orders0: number; orders1: number; lastTick: number; contacts: number; told: number; answered: number; played: number };
  /** Sounds the native host started. */
  plays: number | null;
};

async function session(hosts: [string, string], room: string, extra: string[] = [], shaping: string[] = []): Promise<Peer[]> {
  const relay = Bun.spawn([ogBin(), "relay", "--port", "0", ...shaping], { cwd: repo, stdout: "pipe", stderr: "pipe" });
  try {
    const reader = relay.stdout.getReader();
    let text = "";
    while (!/:(\d+)\//.test(text)) {
      const { value, done } = await reader.read();
      if (done) throw new Error(`og relay exited: ${text}`);
      text += new TextDecoder().decode(value);
    }
    const port = /:(\d+)\//.exec(text)![1]!;
    const ready: { send(message: string): void }[] = [];
    return await Promise.all(
      hosts.map(async (host) => {
        const p = Bun.spawn(["bun", "tests/support/net-peer.ts", "--host", host, "--port", port, "--room", room, "--ticks", "600", ...extra], {
          cwd: pkg,
          stdout: "pipe",
          stderr: "pipe",
          ipc(message, peer) {
            if (message !== "ready") return;
            ready.push(peer);
            if (ready.length === hosts.length) for (const p of ready) p.send("start");
          },
        });
        const [code, out, err] = await Promise.all([p.exited, new Response(p.stdout).text(), new Response(p.stderr).text()]);
        if (code !== 0) throw new Error(`${host} peer exited ${code}: ${err}${out}`);
        return JSON.parse(out.trim().split("\n").pop()!) as Peer;
      }),
    );
  } finally {
    relay.kill();
  }
}

function expectOneWorld(peers: Peer[]): void {
  expect(peers.map((p) => p.status.peer).sort()).toEqual([0, 1]);
  for (const p of peers) {
    expect(p.status.running).toBe(true);
    expect(p.status.startTick!).toBeLessThan(58);
    expect(p.status.desync).toBeNull();
    // Orders at ticks 100 to 380 act inputDelayTicks (2) ticks on: the last at 382.
    expect(p.facts).toMatchObject({ orders0: 30, orders1: 30, lastTick: 382 });
    // Every order drops a ball, which lands at least once.
    expect(p.facts.contacts).toBeGreaterThanOrEqual(60);
    // Each contact is answered once, by one sound.
    expect(p.facts.answered).toBe(p.facts.told);
    expect(p.facts.played).toBe(p.facts.told);
    // A ball lands long after its order is in, so no rollback plays one again or for nothing.
    if (p.plays !== null) expect(p.plays).toBe(p.facts.told);
    expect(p.confirmedHash).not.toBeNull();
  }
  expect(peers[1]!.confirmedHash).toBe(peers[0]!.confirmedHash);
}

test.skipIf(NO_WASM !== null)("a native and a web peer play one lockstep session and confirm one world", async () => {
  const peers = await session(["node", "web"], "xh-lockstep");
  expectOneWorld(peers);
  expect(peers.map((p) => p.host)).toEqual(["node", "web"]);
}, 300_000);

test.skipIf(NO_WASM !== null)("a native and a web peer that roll back through a poor line confirm one world", async () => {
  const peers = await session(["node", "web"], "xh-rollback", ["--rollback", "8"], ["--latency", "60", "--jitter", "20", "--loss", "2"]);
  expectOneWorld(peers);
  expect(Math.max(...peers.map((p) => p.status.rollbacks))).toBeGreaterThan(0);
}, 300_000);
