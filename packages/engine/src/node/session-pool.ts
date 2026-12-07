// Process-isolated OG_SESSION worker pool dispatcher.
//
// Listens on the worktree's primary Unix Domain Socket (or Windows Named Pipe)
// and dispatches incoming runs across N isolated OS child processes
// (`session-worker.ts`), each holding a warm `og.node` + GPU device and serving
// at most 1 run at a time. Crashed or recycled workers are replaced automatically.

import { createConnection, createServer, type Socket } from "node:net";
import { availableParallelism, freemem } from "node:os";
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, mkdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseSessionRequest, type SessionEvent } from "./session-protocol.ts";

export function defaultWorkerCount(): number {
  const cpus = typeof availableParallelism === "function" ? availableParallelism() : 2;
  return Math.max(1, Math.min(4, Math.floor(cpus / 2)));
}

export function resolveWorkerCount(raw?: string): number {
  if (!raw || raw === "auto") return defaultWorkerCount();
  const parsed = Number.parseInt(raw, 10);
  if (!Number.isFinite(parsed) || parsed < 1) {
    throw new Error(`--workers must be 'auto' or a positive integer (got '${raw}')`);
  }
  return Math.min(16, parsed);
}

interface WorkerSlot {
  id: number;
  socketPath: string;
  child: ChildProcess | null;
  ready: boolean;
  busy: boolean;
  exiting: boolean;
  stderrTail: string;
}

interface QueuedClient {
  socket: Socket;
  rawLine: string;
  aborted: boolean;
}

export function startSessionPool(socketPath: string, build: string, workersSpec?: string): void {
  const workerCount = resolveWorkerCount(workersSpec ?? process.env.OG_SESSION_WORKERS);
  const idleLimitMs = Number(process.env.OG_SESSION_IDLE_S ?? 300) * 1000;
  if (!(idleLimitMs > 0)) {
    throw new Error("OG_SESSION_IDLE_S must be a positive number of seconds");
  }
  const environment = Object.entries(process.env).filter(
    (entry): entry is [string, string] => entry[1] !== undefined,
  );
  const workerScript = fileURLToPath(new URL("./session-worker.ts", import.meta.url));
  const poolDir = join(dirname(socketPath), "workers");
  mkdirSync(poolDir, { recursive: true });

  const log = process.stderr.write.bind(process.stderr);
  const slots: WorkerSlot[] = [];
  const queue: QueuedClient[] = [];
  let stopping = false;
  let idleSince = performance.now();
  let seq = 0;

  const spawnSlot = (slot: WorkerSlot) => {
    if (stopping) return;
    const sock = join(poolDir, `w-${slot.id}-${++seq}.sock`);
    rmSync(sock, { force: true });
    slot.socketPath = sock;
    slot.ready = false;
    slot.busy = false;
    slot.exiting = false;
    slot.stderrTail = "";
    const child = spawn(process.execPath, [workerScript, sock, build], {
      stdio: ["ignore", "ignore", "pipe"],
      env: process.env,
    });
    slot.child = child;
    const decoder = new TextDecoder();
    child.stderr?.on("data", (buf: Uint8Array) => {
      const text = decoder.decode(buf);
      if (text.includes("og session worker: ready at ")) {
        slot.ready = true;
        drainQueue();
      } else {
        slot.stderrTail = (slot.stderrTail + text).slice(-4096);
      }
    });
    child.on("exit", () => {
      rmSync(sock, { force: true });
      slot.child = null;
      slot.ready = false;
      slot.busy = false;
      if (!stopping) {
        // Respawn automatically after crash or 128-run retirement.
        setTimeout(() => spawnSlot(slot), 50);
      }
    });
  };

  for (let i = 0; i < workerCount; i++) {
    const slot: WorkerSlot = {
      id: i,
      socketPath: "",
      child: null,
      ready: false,
      busy: false,
      exiting: false,
      stderrTail: "",
    };
    slots.push(slot);
    spawnSlot(slot);
  }

  const pickIdleWorker = (): WorkerSlot | undefined =>
    slots.find((s) => s.ready && !s.busy && !s.exiting && existsSync(s.socketPath));

  const dispatchToWorker = (slot: WorkerSlot, client: QueuedClient) => {
    if (client.aborted || client.socket.destroyed) return;
    slot.busy = true;
    slot.stderrTail = "";
    idleSince = performance.now();
    let sawExit = false;
    const upstream = createConnection(slot.socketPath, () => {
      upstream.write(client.rawLine + "\n");
    });
    const finish = () => {
      slot.busy = false;
      idleSince = performance.now();
      drainQueue();
    };
    upstream.on("data", (chunk) => {
      const text = typeof chunk === "string" ? chunk : new TextDecoder().decode(chunk);
      if (text.includes('"event":"exit"') || text.includes('"event":"rejected"') || text.includes('"event":"busy"')) {
        sawExit = true;
      }
      if (!client.socket.destroyed) client.socket.write(chunk);
    });
    upstream.on("end", () => {
      if (!sawExit && !client.socket.destroyed && slot.stderrTail.trim().length > 0) {
        const event: SessionEvent = {
          event: "stderr",
          text: `og session pool: worker ${slot.id} crashed:\n${slot.stderrTail}\n`,
        };
        client.socket.write(JSON.stringify(event) + "\n");
      }
      if (!client.socket.destroyed) client.socket.end();
      finish();
    });
    upstream.on("error", (err) => {
      if (!client.socket.destroyed) {
        const event: SessionEvent = {
          event: "stderr",
          text: `og session pool: worker ${slot.id} failed: ${err.message}\n`,
        };
        client.socket.write(JSON.stringify(event) + "\n");
        client.socket.write(JSON.stringify({ event: "exit", code: 1 }) + "\n");
        client.socket.end();
      }
      finish();
    });
    client.socket.on("close", () => {
      if (!upstream.destroyed) upstream.destroy();
    });
  };

  const drainQueue = () => {
    while (queue.length > 0) {
      if (queue[0]!.aborted || queue[0]!.socket.destroyed) {
        queue.shift();
        continue;
      }
      const worker = pickIdleWorker();
      if (!worker) break;
      const next = queue.shift()!;
      dispatchToWorker(worker, next);
    }
  };

  const maxQueue = Math.max(8, workerCount * 4);
  const server = createServer((socket) => {
    let input = "";
    let inputBytes = 0;
    let received = false;
    const send = (event: SessionEvent) => {
      if (!socket.destroyed) socket.write(JSON.stringify(event) + "\n");
    };
    socket.setEncoding("utf8");
    socket.setTimeout(10_000, () => socket.destroy());
    socket.on("error", () => socket.destroy());
    socket.on("data", (chunk) => {
      if (received) return;
      input += chunk;
      inputBytes += new TextEncoder().encode(chunk).byteLength;
      if (inputBytes > 1024 * 1024) {
        received = true;
        socket.end(JSON.stringify({ event: "rejected", reason: "request exceeds 1 MiB" }) + "\n");
        return;
      }
      const newline = input.indexOf("\n");
      if (newline < 0) return;
      received = true;
      socket.setTimeout(0);

      if (stopping || queue.length >= maxQueue) {
        send({ event: "busy" });
        socket.end();
        return;
      }

      const rawLine = input.slice(0, newline);
      input = "";
      try {
        const call = parseSessionRequest(JSON.parse(rawLine));
        if (call.build !== build) throw new Error("session belongs to a different engine build");
        const ignored = new Set(["_", "SHLVL", "PWD", "OLDPWD"]);
        const actual = environment.filter(([key]) => !ignored.has(key)).sort();
        const expected = Object.entries(call.env)
          .filter(([key]) => !ignored.has(key))
          .sort();
        if (JSON.stringify(actual) !== JSON.stringify(expected)) {
          throw new Error("session environment differs from the command");
        }
      } catch (error) {
        send({ event: "rejected", reason: error instanceof Error ? error.message : String(error) });
        socket.end();
        return;
      }

      const item: QueuedClient = { socket, rawLine, aborted: false };
      socket.on("close", () => {
        item.aborted = true;
      });
      queue.push(item);
      drainQueue();
    });
  });

  server.on("error", (error) => {
    log(`og session pool: ${error.message}\n`);
    process.exit(1);
  });
  server.maxConnections = Math.max(32, workerCount * 8);
  server.listen(socketPath, () => {
    log(`og session pool: listening at ${socketPath} (pid ${process.pid}, workers=${workerCount})\n`);
  });

  const stop = (code = 0) => {
    if (stopping) return;
    stopping = true;
    for (const q of queue.splice(0)) {
      if (!q.socket.destroyed) q.socket.end();
    }
    for (const s of slots) {
      s.exiting = true;
      s.child?.kill("SIGTERM");
    }
    server.close(() => {
      rmSync(poolDir, { recursive: true, force: true });
      rmSync(socketPath, { force: true });
      process.exit(code);
    });
    const killTimer = setTimeout(() => {
      for (const s of slots) s.child?.kill("SIGKILL");
      rmSync(poolDir, { recursive: true, force: true });
      process.exit(code);
    }, 3_000) as unknown as { unref?(): void };
    killTimer.unref?.();
  };

  process.on("SIGTERM", () => stop(0));
  process.on("SIGINT", () => stop(0));

  const idleTimer = setInterval(() => {
    const anyBusy = slots.some((s) => s.busy) || queue.length > 0;
    const idle = performance.now() - idleSince;
    if (!anyBusy && (idle > idleLimitMs || (idle > 1000 && freemem() < 256 * 1024 * 1024))) {
      log("og session pool: exiting on idle timeout or low memory\n");
      stop(0);
    }
  }, 1000) as unknown as { unref?(): void };
  idleTimer.unref?.();
}
