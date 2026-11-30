// Every og --json command emits NDJSON, possibly after launcher install
// events, and terminates with an object carrying ok. The terminal object
// is the command result; earlier lines are progress, not competing results.

export function readOgJson<T extends object>(result: { error?: Error; status: number | null; stdout: string; stderr: string }): T & {ok: boolean} {
  if (result.error) throw result.error;
  let terminal: (T & {ok: boolean}) | undefined;
  for (const line of result.stdout.split(/\r?\n/).filter((line) => line.trim() !== "")) {
    const value: unknown = JSON.parse(line);
    if (typeof value !== "object" || value === null || Array.isArray(value)) throw new Error("og: expected a JSON object on each stdout line");
    if ("event" in value && value.event === "error") {
      const error = value as { code?: unknown; message?: unknown };
      throw new Error(`og: ${error.code}: ${error.message}`);
    }
    terminal = value as T & {ok: boolean};
  }
  if (result.status !== 0) throw new Error(result.stderr.trim() || `og exited ${result.status}`);
  if (typeof terminal?.ok !== "boolean") throw new Error("og: missing terminal ok result");
  if (!terminal.ok) throw new Error(result.stderr.trim() || JSON.stringify(terminal));
  return terminal;
}
