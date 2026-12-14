// The CLI owns watching, cooking and publication. Each reply releases the
// corresponding temporary bundle; do not acknowledge before runUi cleans up.
import { createInterface } from "node:readline";
import { runUi } from "./ui-run.ts";

interface Plan {
  revision: number;
  entry: string;
  root: string;
  out: string;
  args: string[];
}

export async function renderRevision({ revision, entry, root, out, args }: Plan, stderr: { write(text: string): void } = process.stderr): Promise<Record<string, unknown>> {
  let result = "";
  let diagnostic = "";
  try {
    const code = await runUi(["preview", "--entry", entry, "--root", root, "--out", out, "--json", ...args], {
      stdout: { write(text) { result += text; } },
      stderr: { write(text) { diagnostic = text.trim(); stderr.write(text); } },
    }, { live: true });
    if (code !== 0) return { revision, error: diagnostic || `UI preview exited ${code}` };
    return { revision, ...JSON.parse(result) };
  } catch (error) {
    return { revision, error: error instanceof Error ? error.stack ?? error.message : String(error) };
  }
}

if (import.meta.main) {
  for await (const line of createInterface({ input: process.stdin })) {
    const reply = await renderRevision(JSON.parse(line));
    process.stdout.write(`\nui-result:${JSON.stringify(reply)}\n`);
  }
}
