// A conversation. The player picks a written question or says anything at all.
// A written question has a written answer, which is enough to finish the game.
// What he types goes to the character's mind (og.mind.request, which
// server/main.ts answers); with no mind, or none in time, the written answer
// nearest to his words is given instead, so the talk never stops.
import { bool, defineEvent, defineResource, defineSystem, f64, og, str, u32, type World } from "@origingame/engine";
import { CHOICES, Case, FACTS, TOPICS, accuse, foundOf, knows, learn, type Fact, type Part, type Who } from "./case.ts";
import { must } from "./must.ts";
import { FACED } from "./people.ts";
import { Speaking } from "./player.ts";
import { runStore } from "./restart.ts";
import { screens } from "./ui.tsx";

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
  /** The tick the one who speaks falls silent. */
  spoken: u32(0),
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
    const greeting = speaking.who !== talk.with;
    if (greeting) Object.assign(talk, { with: speaking.who, asked: "", line: "", key: speaking.who ? `hello.${speaking.who}` : "", request: 0, spoken: 0 });
    const said = greeting ? "" : talk.line || talk.key;

    const who = talk.with as Who | "";
    if (!who) return;
    if (world.events(Leave).length) {
      speaking.who = "";
      Object.assign(talk, { with: "", request: 0, key: "", line: "", spoken: 0 });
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
    // A line lasts as long as it takes to say, about five characters a second in Chinese and fifteen in English.
    if ((talk.line || talk.key) !== said) talk.spoken = talk.request ? 0 : world.tick + (talk.line || og.i18n.t(world, talk.key)).length * (og.i18n.locale(world).active.startsWith("zh") ? 12 : 4);
  },
);

/** A mouth moves while its line lasts. Head and eyes hold the detective's while they speak, and every few seconds the eyes leave his for a moment. */
export const Faces = defineSystem("Faces", { reads: [Talk, og.Transform], writes: [og.Blendshapes, og.LookAt], after: ["Conversation"] }, (_q, _time, world) => {
  const him = world.find("detective");
  if (him === null) return;
  const talk = must(world.resource(Talk)), me = must(world.get(him, og.Transform)).position;
  const beat = world.tick % 350, away = Math.max(0, Math.min(1, (beat - 280) / 8, (350 - beat) / 8));
  for (const who of FACED) {
    const speaking = talk.with === who;
    must(world.set(world.find(who)!, og.Blendshapes, { speech: speaking && world.tick < talk.spoken ? 0.45 : 0 }));
    for (const [part, share, wander, height] of [["head", 0.75, 0.12, 1.42], ["eyes", 1, 0.5, 1.62]] as const) {
      const e = world.find(`${who}/${part}`)!, w = must(world.get(e, og.LookAt)).weight;
      must(world.set(e, og.LookAt, { target: { x: me.x - away * wander, y: me.y + height - away * wander * 0.3, z: me.z }, weight: w + ((speaking ? share : 0) - w) * 0.1 }));
    }
  }
});
