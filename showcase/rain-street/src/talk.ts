// A conversation. The player picks a written question or says anything at all.
// A written question has a written answer, which is enough to finish the game.
// What he types goes to the character's mind (og.mind.request, which
// server/main.ts answers); with no mind, or none in time, the written answer
// nearest to his words is given instead, so the talk never stops.
import { bool, defineEvent, defineResource, defineSystem, f64, og, str, u32, type World } from "@origingame/engine";
import { CHOICES, Case, FACTS, TOPICS, accuse, foundOf, knows, learn, type Fact, type Part, type Who } from "./case.ts";
import { must } from "./must.ts";
import { Speaking } from "./player.ts";
import { runStore, screens } from "./ui.tsx";

export const Say = defineEvent("Say", { text: str(480) });
export const Ask = defineEvent("Ask", { fact: str(32) });
export const Leave = defineEvent("Leave", { ok: bool(true) });
export const Accuse = defineEvent("Accuse", { who: str(16), presence: str(32), alibi: str(32), motive: str(32) });

/** The longest a character is waited for, in ticks. */
const PATIENCE = 60 * 11;
export const PROMPT_MAX = 120;

export const Talk = defineResource("Talk", {
  with: str(16, ""),
  /** What he said last, and the answer: words, or a key of the game's strings. */
  asked: str(480, ""), line: str(1600, ""), key: str(64, ""),
  request: f64(0), since: u32(0), asks: u32(0), answered: u32(0), written: u32(0),
});

export function topicsOf(who: Who, found: number): { fact: Fact; known: boolean }[] {
  return TOPICS[who].filter((t) => !t.after || knows(found, t.after)).map((t) => ({ fact: t.fact, known: knows(found, t.fact) }));
}

function write(world: World, who: Who, text: string): void {
  const talk = must(world.resource(Talk)), found = must(world.resource(Case)).found;
  const t = TOPICS[who].find((x) => (!x.after || knows(found, x.after)) && x.words.test(text));
  talk.written += 1;
  Object.assign(talk, { request: 0, line: "", key: t ? `a.${t.fact}` : `deflect.${who}` });
  if (t) learn(world, t.fact);
}

/** Hears an accusation, which is made on a screen that holds the street. */
export const Verdict = defineSystem("Verdict", { reads: [Accuse], writes: [Case, Speaking, screens.Request] }, (_q, _time, world) => {
  for (const a of world.events(Accuse)) {
    accuse(world, a.who, { presence: a.presence, alibi: a.alibi, motive: a.motive } satisfies Record<Part, string>);
    must(world.resource(Speaking)).who = "";
    screens.request(world, "go", "ending");
  }
});

export const Conversation = defineSystem(
  "Conversation",
  {
    reads: [og.Input, Say, Ask, Leave, og.PlatformAnswered, og.Transform],
    writes: [Talk, Case, Speaking, og.AnimationGraph],
    after: ["Player"],
    state: "session",
    value: "playing",
  },
  (_q, _time, world) => {
    const talk = must(world.resource(Talk)), speaking = must(world.resource(Speaking));
    if (speaking.who !== talk.with) Object.assign(talk, { with: speaking.who, asked: "", line: "", key: speaking.who ? `hello.${speaking.who}` : "", request: 0 });

    const who = talk.with as Who | "";
    if (!who) return;
    if (world.events(Leave).length) {
      speaking.who = "";
      Object.assign(talk, { with: "", request: 0, key: "", line: "" });
      must(og.anim.setParams(world, world.find(who)!, { talk: 0 }));
      return;
    }
    const topics = topicsOf(who, must(world.resource(Case)).found);
    const keyed = topics.filter((_, i) => og.input.isActionJustPressed(world, CHOICES[i]!));
    for (const { fact } of [...world.events(Ask), ...keyed]) {
      const topic = topics.find((t) => t.fact === fact);
      if (!topic || talk.request) continue;
      Object.assign(talk, { asked: "", line: "", key: `a.${topic.fact}` });
      learn(world, topic.fact);
    }
    for (const { text } of world.events(Say)) {
      const prompt = [...text.trim()].slice(0, PROMPT_MAX).join("");
      if (!prompt || talk.request) continue;
      talk.asked = prompt;
      const extra = { who, run: og.ui.scope(world, "reset").get(runStore(world)), lang: og.i18n.locale(world).active.startsWith("en") ? "en" : "zh", found: foundOf(must(world.resource(Case)).found).filter((f) => !f.includes(".")) };
      const sent = og.platform.supports(world, "mind.complete") ? og.mind.request(world, world.find(who)!, { prompt, radius: 0, extra }) : null;
      if (sent?.ok) Object.assign(talk, { request: sent.value, since: world.tick, asks: talk.asks + 1, line: "", key: "thinking" });
      else write(world, who, prompt);
    }
    if (talk.request) {
      const result = og.platform.result(world, talk.request);
      if (result?.ok) {
        const data = result.data as { text?: unknown; actions?: { action?: string; payload?: { fact?: string } }[] } | null;
        if (typeof data?.text === "string" && data.text) {
          Object.assign(talk, { request: 0, line: data.text.slice(0, 400), key: "", answered: talk.answered + 1 });
          for (const a of data.actions ?? []) {
            const fact = a.payload?.fact as Fact;
            // A mind gives away only what this character knows and the player could ask by now.
            if (a.action === "tell" && FACTS.includes(fact) && topicsOf(who, must(world.resource(Case)).found).some((t) => t.fact === fact)) learn(world, fact);
          }
        } else write(world, who, talk.asked);
      } else if (result || world.tick - talk.since > PATIENCE) write(world, who, talk.asked);
    }
    must(og.anim.setParams(world, world.find(who)!, { talk: talk.request ? 0 : 1 }));
  },
);
