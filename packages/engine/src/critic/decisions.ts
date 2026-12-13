// Host only. A provider chooses among supplied labels; it never writes a
// command, probe path or patch. The first option is the offline default.
export type Question = { type: "choice"; instructions: string; criteria: Record<string, string> };
export type Batch = { input: string; images?: string[]; questions: Record<string, Question> };
export type Answers = Record<string, { choice: string; confidence?: number }>;
export type DecisionProvider = (batch: Batch, signal: AbortSignal) => Promise<Answers>;
export type DecisionRecord = { batch: Batch; answers: Answers; source: "provider" | "offline" | "timeout" | "invalid" | "error" };

/** Native named-choice Decisions protocol. Supply credentials from the host, never from a game. */
export function decisionEndpoint(url: string, model: string, bearer: string): DecisionProvider {
  if (new URL(url).protocol !== "https:" || !model || !bearer) throw new Error("expected HTTPS decision endpoint, model and token");
  return async (batch, signal) => {
    const input = batch.images?.length ? [{ type: "text", text: batch.input },
      ...batch.images.map(data => ({ type: "image", data, mime_type: "image/png" }))] : batch.input;
    const response = await fetch(url, {
      method: "POST", signal, redirect: "error",
      headers: { Authorization: `Bearer ${bearer}`, "Content-Type": "application/json" },
      body: JSON.stringify({ model, input, questions: batch.questions }),
    });
    if (!response.ok) throw new Error(`decision HTTP ${response.status}`);
    return (await response.json()).answers;
  };
}

function checked(batch: Batch, raw: Answers): Answers | undefined {
  if (!raw || Object.keys(raw).length !== Object.keys(batch.questions).length) return;
  const answers: Answers = Object.create(null);
  for (const [name, question] of Object.entries(batch.questions)) {
    const answer = raw[name];
    if (!answer || typeof answer.choice !== "string" || !Object.hasOwn(question.criteria, answer.choice)) return;
    const { choice, confidence } = answer;
    if (confidence !== undefined && (!Number.isFinite(confidence) || confidence < 0 || confidence > 1)) return;
    answers[name] = confidence === undefined ? { choice } : { choice, confidence };
  }
  return answers;
}

/** Cache scope is one session. Passing a tape disables all network calls and fails closed on changed evidence. */
export function decisions(options: { provider?: DecisionProvider; timeoutMs?: number; replay?: readonly DecisionRecord[] } = {}) {
  const { provider, timeoutMs = 3000, replay } = options;
  if (!Number.isSafeInteger(timeoutMs) || timeoutMs < 1 || timeoutMs > 2147483647) throw new Error("invalid decision timeout");
  const records: DecisionRecord[] = [];
  const cache = new Map<string, Promise<DecisionRecord>>();
  const tape = new Map(replay?.map(r => [JSON.stringify(r.batch), r]));
  if (replay && tape.size !== replay.length) throw new Error("duplicate replay entry");
  async function resolve(batch: Batch, key: string): Promise<DecisionRecord> {
    if (replay) {
      const entry = tape.get(key);
      const answers = entry && checked(batch, entry.answers);
      if (!entry || !answers) throw new Error("decision replay mismatch");
      return { batch, answers, source: entry.source };
    }
    let source: DecisionRecord["source"] = "offline";
    if (provider) {
      const controller = new AbortController();
      let timer: ReturnType<typeof setTimeout> | undefined;
      try {
        const timeout = new Promise<never>((_, reject) => {
          timer = setTimeout(() => { controller.abort(); reject(new Error("timeout")); }, timeoutMs);
        });
        const answers = checked(batch, await Promise.race([provider(structuredClone(batch), controller.signal), timeout]));
        if (answers) return { batch, answers, source: "provider" };
        source = "invalid";
      } catch {
        source = controller.signal.aborted ? "timeout" : "error";
      } finally {
        clearTimeout(timer);
      }
    }
    const answers = Object.fromEntries(Object.entries(batch.questions).map(([name, q]) => [name, { choice: Object.keys(q.criteria)[0] }]));
    return { batch, answers, source };
  }
  return {
    get records() { return structuredClone(records); },
    async ask(input: unknown, questions: Batch["questions"], images: string[] = []) {
      const entries = Object.entries(questions);
      if (!entries.length || entries.length > 1000 || entries.some(([key, q]) => !/^[A-Za-z0-9_-]{1,64}$/.test(key) ||
        Object.keys(q.criteria).length < 2 || Object.keys(q.criteria).length > 255)) throw new Error("invalid decision batch");
      const batch = { input: JSON.stringify(input), questions: structuredClone(questions), ...(images.length ? { images: [...images] } : {}) };
      const key = JSON.stringify(batch);
      let pending = cache.get(key);
      if (!pending) {
        pending = resolve(batch, key).then(record => { records.push(record); return record; });
        cache.set(key, pending);
      }
      return structuredClone(await pending);
    },
  };
}

export type Session = ReturnType<typeof decisions>;
