// Local OG_SESSION entrypoint delegating to the process-isolated worker pool
// (`session-pool.ts` + `session-worker.ts`). One canonical implementation.
import { realpathSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { startSessionPool } from "./session-pool.ts";
export { REJECTED_SESSION_FLAGS, parseSessionRequest, type SessionEvent, type SessionRequest } from "./session-protocol.ts";
export { defaultWorkerCount, resolveWorkerCount, startSessionPool } from "./session-pool.ts";

function main(): void {
  const args = process.argv.slice(2);
  const positional: string[] = [];
  let workers: string | undefined;
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--workers") {
      workers = args[++i];
    } else {
      positional.push(args[i]!);
    }
  }
  const [socketPath, build] = positional;
  if (!socketPath || !build) {
    throw new Error("og session requires a socket and build identity");
  }
  startSessionPool(socketPath, build, workers);
}

if (
  process.argv[1] &&
  realpathSync(fileURLToPath(import.meta.url)) === realpathSync(resolve(process.argv[1]))
) {
  main();
}
