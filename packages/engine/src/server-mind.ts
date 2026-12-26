// og.mind.request answered by the game's own server: a platform that answers
// no `mind.complete` hands it to the action of that name in the attached
// server's contract. The model's key stays in the server's process.

import { withMindProvider, type MindCompletionResponse, type PlatformProvider } from "./provider.ts";
import type { ServerHost } from "./server-host.ts";

const METHOD = "mind.complete";

/** The longest a completion is waited for; a game may stop waiting sooner. */
const TIMEOUT_MS = 20_000;

/**
 * `platform`, with `mind.complete` answered by `server` while it is connected and its contract
 * declares that action; `platform` itself when it answers the method, or the server does not.
 * The action takes `{ entity, prompt, context, extra }`, the last two as JSON text (`s.str`
 * bounds them), and returns `{ text, actions? }`; its refusals keep their codes.
 */
export function withServerMind(platform: PlatformProvider, server: ServerHost): PlatformProvider {
  if (platform.capabilities.includes(METHOD) || !server.connected || !server.actions?.includes(METHOD)) return platform;
  let calls = 0;
  return withMindProvider(platform, {
    name: "server",
    complete: ({ entity, prompt, context, extra }) =>
      new Promise((resolve, reject) => {
        const refuse = (code: string, message: string) => reject(Object.assign(new Error(message), { code }));
        const timer = setTimeout(() => refuse("timeout", `the game server did not answer ${METHOD} in ${TIMEOUT_MS / 1000} s`), TIMEOUT_MS);
        const args = { entity, prompt, context: JSON.stringify(context), extra: JSON.stringify(extra ?? null) };
        server.handle([{ request: ++calls, kind: "action", method: METHOD, args, idempotencyKey: "", tick: 0 }], (_request, answer) => {
          clearTimeout(timer);
          if (answer.ok) resolve(answer.data as MindCompletionResponse);
          else refuse(answer.error.code, answer.error.message);
        });
      }),
  });
}
