// The host and its owner are one process: killing a timed-out starter cannot
// leave a renderer behind. The public probe listener is also the lifetime lock
// (including across projects). It proxies the run's OS-assigned private probe;
// authenticated lifecycle requests never go to a potentially reused game/PID.
import { renameSync, writeFileSync } from "node:fs";
import { createConnection, createServer } from "node:net";
import { Console } from "node:console";
import { Writable } from "node:stream";

// This package declares the small host API it uses, not all of @types/node.
declare module "node:fs" {
  export function writeFileSync(path: string, data: string | Uint8Array, options: { mode: number }): void;
}
declare module "node:net" {
  export function createConnection(options: { port: number; host: string }): SessionSocket;
}

// These sockets intentionally stay binary; the warm host's declared sockets
// use setEncoding("utf8"). Keep that host's overloads and behavior untouched.
interface SessionSocket {
  on(event: "data", listener: (data: Uint8Array) => void): void;
  on(event: "error", listener: (error: Error) => void): void;
  on(event: "close", listener: () => void): void;
  off(event: "data", listener: (data: Uint8Array) => void): void;
  setTimeout(ms: number, listener?: () => void): void;
  write(data: Uint8Array): boolean;
  end(data: string): void;
  pipe(destination: SessionSocket): SessionSocket;
  destroy(): void;
}
const stdin = (process as unknown as { stdin: {
  setEncoding(encoding: "utf8"): void;
  on(event: "data", listener: (chunk: string) => void): void;
  on(event: "end", listener: () => void): void;
} }).stdin;
const encode = new TextEncoder();
const decode = new TextDecoder();
const concat = (a: Uint8Array, b: Uint8Array): Uint8Array => {
  const bytes = new Uint8Array(a.length + b.length);
  bytes.set(a);
  bytes.set(b, a.length);
  return bytes;
};

const args = process.argv.slice(2);
const take = (flag: string) => {
  const at = args.indexOf(flag);
  if (at < 0 || args[at + 1] === undefined) throw new Error(`${flag} needs a value`);
  return args.splice(at, 2)[1]!;
};
const state = take("--state");
const log = take("--log");
const port = Number(take("--port"));
if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error("invalid session port");
const token = Array.from(crypto.getRandomValues(new Uint8Array(32)), byte => byte.toString(16).padStart(2, "0")).join("");
const abort = new AbortController();
let privatePort: number | undefined;
let running = true;
let code: number | null = null;
let stopping = false;
let ownsPort = false;
const sockets = new Set<SessionSocket>();
const snapshot = () => ({ token, pid: process.pid, port, running, ready: running && privatePort !== undefined && !stopping, stopping, code });
const save = () => {
  if (!ownsPort) return;
  const temporary = `${state}.${token}.tmp`;
  writeFileSync(temporary, JSON.stringify(snapshot()), { mode: 0o600 });
  renameSync(temporary, state);
};
let tail: Uint8Array = new Uint8Array(0);
const record = (text: string) => {
  tail = concat(tail, encode.encode(text)).slice(-64 * 1024);
  writeFileSync(log, tail);
};
const finish = (exit: number): never => {
  running = false;
  code = exit;
  try { save(); } finally { process.exit(exit); }
};
const stop = () => {
  if (stopping) return;
  stopping = true;
  abort.abort();
  save();
  // Bound shutdown if the host ignores cancellation while still yielding.
  // A blocked native call cannot answer control: the CLI reports it unconfirmed,
  // never signals a saved PID. During startup it has the owned process handle.
  setTimeout(() => finish(143), 5000);
};
const server = createServer(connection => {
  const socket = connection as unknown as SessionSocket;
  sockets.add(socket);
  socket.on("close", () => sockets.delete(socket));
  socket.on("error", () => socket.destroy());
  socket.setTimeout(1000, () => socket.destroy());
  let input: Uint8Array = new Uint8Array(0);
  const first = (chunk: Uint8Array) => {
    input = concat(input, chunk);
    if (input.length > 8192) { socket.destroy(); return; }
    if (input[0] !== 123) {
      socket.off("data", first);
      if (privatePort === undefined || stopping) { socket.destroy(); return; }
      socket.setTimeout(0);
      const upstream = createConnection({ port: privatePort, host: "127.0.0.1" });
      upstream.on("error", () => socket.destroy());
      socket.on("close", () => upstream.destroy());
      upstream.on("close", () => socket.destroy());
      upstream.write(input);
      socket.pipe(upstream).pipe(socket);
      return;
    }
    const newline = input.indexOf(10);
    if (newline < 0) return;
    socket.off("data", first);
    try {
      const request = JSON.parse(decode.decode(input.subarray(0, newline)));
      if (request.token !== token || !["status", "stop"].includes(request.action)) { socket.destroy(); return; }
      if (request.action === "stop") stop();
      socket.end(`${JSON.stringify(snapshot())}\n`);
    } catch { socket.destroy(); }
  };
  socket.on("data", first);
}) as unknown as {
  on(event: "error", listener: (error: Error) => void): void;
  listen(options: { port: number; host: string; exclusive: boolean }, listener: () => void): void;
};
// A disconnected CLI cancels startup until it explicitly acknowledges ready.
// Thereafter this process is intentionally independent of that invocation.
let detached = false;
stdin.setEncoding("utf8");
let input = "";
stdin.on("data", chunk => {
  input += chunk;
  if (input === `detach ${token}\n` && privatePort !== undefined) detached = true;
  else if (input.length > 128) stop();
});
stdin.on("end", () => { if (!detached) stop(); });
for (const signal of ["SIGINT", "SIGTERM"] as const) process.on(signal, stop);
// Never touch the previous owner's state/log unless this process owns the
// actual public port. EADDRINUSE is a refusal, not a reason to unlink anything.
await new Promise<void>((resolve, reject) => {
  server.on("error", reject);
  server.listen({ port, host: "127.0.0.1", exclusive: true }, resolve);
});
ownsPort = true;
writeFileSync(log, "", { mode: 0o600 });
save();
if (abort.signal.aborted) finish(130);
const diagnostics = new Writable({ write(chunk, _encoding, done) {
  record(decode.decode(chunk));
  done();
} });
globalThis.console = new Console({ stdout: diagnostics, stderr: diagnostics, ignoreErrors: false });
try {
  const { run } = await import("./run.ts");
  const output = {
    stdout: { write(text: string) {
      record(text);
      const ready = /^probe: ws:\/\/127\.0\.0\.1:(\d+)\/probe\n$/.exec(text);
      if (ready) { privatePort = Number(ready[1]); save(); }
    } },
    stderr: { write: record },
  };
  code = await run([...args, "--port", "0", "--realtime", "--json"], output, { signal: abort.signal });
} catch (error) {
  record(`${error instanceof Error ? error.stack : error}\n`);
  code = 1;
}
for (const socket of sockets) socket.destroy();
// Write the final state while still owning the listener. Releasing it first
// would let an old owner overwrite the next owner's state on restart.
finish(code ?? 1);
