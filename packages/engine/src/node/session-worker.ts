// Isolated OS worker process spawned by `session-pool.ts`.
// Holds one warm `og.node` native addon + GPU device, serves strictly 1 run/suite
// at a time with full world teardown between runs, and recycles after MAX_RUNS.

import { createServer } from "node:net";
import { dirname, join, resolve } from "node:path";
import { realpathSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Console } from "node:console";
import { Writable } from "node:stream";
import { native } from "./index.ts";
import { run } from "./run.ts";
import { runUi } from "./ui-run.ts";
import { freezeInputs } from "./session-inputs.ts";
import { parseSessionRequest, type SessionEvent, type SessionRequest } from "./session-protocol.ts";

/** Maximum runs served before a worker exits cleanly for pool replacement. */
export const WORKER_MAX_RUNS = 128;

export function startSessionWorker(socketPath: string, build: string): void {
  const environment = Object.entries(process.env).filter(
    (entry): entry is [string, string] => entry[1] !== undefined,
  );
  const inputs = join(dirname(socketPath), `inputs-${process.pid}`);
  const log = process.stderr.write.bind(process.stderr);
  let busy = false;
  let served = 0;
  let stopping = false;
  let currentAbort: AbortController | null = null;
  let inflight: Promise<void> = Promise.resolve();

  native().og_node_resident(true);

  const server = createServer((socket) => {
    let input = "";
    let inputBytes = 0;
    let received = false;
    const abort = new AbortController();
    const send = (event: SessionEvent) => {
      if (!socket.destroyed) socket.write(JSON.stringify(event) + "\n");
    };
    socket.setEncoding("utf8");
    socket.setTimeout(10_000, () => socket.destroy());
    socket.on("close", () => abort.abort());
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
      if (stopping || busy || served >= WORKER_MAX_RUNS) {
        send({ event: "busy" });
        socket.end();
        return;
      }
      let call: SessionRequest;
      let frozen: ReturnType<typeof freezeInputs>;
      try {
        call = parseSessionRequest(JSON.parse(input.slice(0, newline)));
        input = "";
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
      try {
        frozen = freezeInputs(call.argv, call.cwd, inputs);
      } catch (error) {
        send({ event: "stderr", text: `og session worker: input admission failed: ${String(error)}\n` });
        send({ event: "exit", code: 75 });
        socket.end();
        return;
      }

      busy = true;
      served++;
      currentAbort = abort;
      send({ event: "accepted" });

      inflight = (async () => {
        const stdout = process.stdout.write;
        const stderr = process.stderr.write;
        const origConsole = globalThis.console;
        let written = 0;
        try {
          if (abort.signal.aborted) return;
          process.chdir(call.cwd);
          const write = (event: "stdout" | "stderr", text: string) => {
            const wire = JSON.stringify({ event, text }) + "\n";
            written += new TextEncoder().encode(wire).byteLength;
            if (written > 16 * 1024 * 1024) throw new Error("session output exceeds 16 MiB");
            if (socket.writableLength > 1024 * 1024) {
              socket.destroy();
              throw new Error("session output consumer stopped reading");
            }
            if (!socket.destroyed) socket.write(wire);
            return true;
          };
          const output = {
            stdout: { write: (text: string) => write("stdout", text) },
            stderr: { write: (text: string) => write("stderr", text) },
          };
          process.stdout.write = output.stdout.write;
          process.stderr.write = output.stderr.write;
          const stream = (event: "stdout" | "stderr") =>
            new Writable({
              write(chunk, _encoding, done) {
                write(event, new TextDecoder().decode(chunk));
                done();
              },
            });
          globalThis.console = new Console({
            stdout: stream("stdout"),
            stderr: stream("stderr"),
            ignoreErrors: false,
          });
          const control = {
            signal: abort.signal,
            ...(frozen.inputRoot ? { inputRoot: frozen.inputRoot } : {}),
          };
          const code =
            call.kind === "ui"
              ? await runUi(frozen.argv, output, {
                  ...control,
                  moduleLoaded: () => {
                    served++;
                  },
                })
              : await run(frozen.argv, output, control);
          send({ event: "exit", code });
        } catch (error) {
          const text = error instanceof Error ? (error.stack ?? error.message) : String(error);
          send({
            event: "stderr",
            text: new TextDecoder().decode(new TextEncoder().encode(text).subarray(0, 64 * 1024)) + "\n",
          });
          send({ event: "exit", code: 1 });
        } finally {
          process.stdout.write = stdout;
          process.stderr.write = stderr;
          globalThis.console = origConsole;
          frozen.dispose();
          currentAbort = null;
          busy = false;
          socket.setTimeout(10_000);
          socket.end();
          if (served >= WORKER_MAX_RUNS) shutdown(75);
        }
      })().catch((error: unknown) => {
        log(`og session worker: cleanup failed: ${String(error)}\n`);
        native().og_node_resident(false);
        process.exit(1);
      });
    });
  });

  server.on("error", (error) => {
    log(`og session worker: ${error.message}\n`);
    process.exit(1);
  });
  server.listen(socketPath, () => {
    log(`og session worker: ready at ${socketPath} (pid ${process.pid})\n`);
  });

  const shutdown = (code = 0) => {
    if (stopping) return;
    stopping = true;
    currentAbort?.abort();
    const closed = new Promise<void>((resolveClose) => server.close(() => resolveClose()));
    void Promise.all([inflight, closed]).finally(() => {
      native().og_node_resident(false);
      rmSync(inputs, { recursive: true, force: true });
      rmSync(socketPath, { force: true });
      process.exit(code);
    });
  };

  process.on("SIGTERM", () => shutdown(0));
  process.on("SIGINT", () => shutdown(0));
}

if (
  process.argv[1] &&
  realpathSync(fileURLToPath(import.meta.url)) === realpathSync(resolve(process.argv[1]))
) {
  const [socketPath, build] = process.argv.slice(2);
  if (!socketPath || !build) {
    throw new Error("session-worker requires <socketPath> <build>");
  }
  startSessionWorker(socketPath, build);
}
