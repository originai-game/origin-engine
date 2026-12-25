import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { ogBin } from "./og-bin.ts";

declare const Bun: any;
const pkg = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** Two peers (net-peer.ts) of `game`, a module beside this one, through an `og relay` shaped by `shaping`: the end of each. */
export async function session(game: string, extra: string[], shaping: string[]) {
  const relay = Bun.spawn([ogBin(), "relay", "--port", "0", ...shaping], { cwd: pkg, stdout: "pipe", stderr: "pipe" });
  try {
    const reader = relay.stdout.getReader();
    let text = "";
    while (!/:(\d+)\//.test(text)) {
      const { value, done } = await reader.read();
      if (done) throw new Error(`og relay exited: ${text}`);
      text += new TextDecoder().decode(value);
    }
    const port = /:(\d+)\//.exec(text)![1]!, ready: { send(message: string): void }[] = [];
    return await Promise.all([0, 1].map(async () => {
      const p = Bun.spawn(["bun", "tests/support/net-peer.ts", "--game", game, "--host", "node", "--port", port, "--room", "pair", "--ticks", "600", ...extra], {
        cwd: pkg, stdout: "pipe", stderr: "pipe",
        ipc(message: unknown, peer: { send(message: string): void }) {
          if (message === "ready" && ready.push(peer) === 2) for (const q of ready) q.send("start");
        },
      });
      const [code, out, err] = await Promise.all([p.exited, new Response(p.stdout).text(), new Response(p.stderr).text()]);
      if (code !== 0) throw new Error(`peer exited ${code}: ${err}${out}`);
      return JSON.parse(out.trim().split("\n").pop()!);
    }));
  } finally { relay.kill(); }
}
