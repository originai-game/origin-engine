// The case: what can be found out, who knows it, and what an accusation needs.
// A fact comes from a thing looked at, or from a person: by picking a written
// question, or in free talk, when the character's answer gives it away.
import { bool, defineResource, str, u32, type World } from "@origingame/engine";
import { must } from "./must.ts";

export type Who = "mei" | "song" | "gao" | "officer";
export const FACTS = [
  "clock", "safe", "umbrella", "scale", "pledge", "register",
  "mei.saw", "mei.power", "mei.gao", "song.alibi", "song.umbrella", "song.pledge",
  "gao.debt", "gao.route", "gao.tape", "officer.scene", "officer.time", "officer.rule",
] as const;
export type Fact = (typeof FACTS)[number];
/** The things in the rooms: looking at one finds its fact. */
export const THINGS: Record<string, Fact> = { "pawn/clock": "clock", "pawn/safe": "safe", "pawn/stand": "umbrella", "pharmacy/scale": "scale", "pharmacy/pledge": "pledge", "noodle/register": "register" };
/** What a person can be asked, in order; `after` must be known before the question is thought of. */
export const TOPICS: Record<Who, readonly { fact: Fact; after?: Fact; words: RegExp }[]> = {
  mei: [
    { fact: "mei.saw", words: /看见|看到|可疑|人影|谁|黑伞|see|saw|anyone|umbrella/i },
    { fact: "mei.power", words: /停电|电闸|灯|power|light|dark/i },
    { fact: "mei.gao", words: /小高|送餐|外卖|小票|gao|deliver/i },
  ],
  song: [
    { fact: "song.alibi", words: /哪里|哪儿|在哪|做什么|干什么|11|十一点|不在场|称药|where|doing|alibi/i },
    { fact: "song.umbrella", after: "umbrella", words: /伞|umbrella/i },
    { fact: "song.pledge", after: "pledge", words: /当票|押|处方章|pledge|ticket|pawn/i },
  ],
  gao: [
    { fact: "gao.debt", words: /欠|钱|吵|debt|money|argu|owe/i },
    { fact: "gao.route", words: /哪里|哪儿|在哪|送|旅馆|where|deliver|hotel/i },
    { fact: "gao.tape", after: "umbrella", words: /伞|胶布|umbrella|tape/i },
  ],
  officer: [
    { fact: "officer.scene", words: /现场|死|伤|尸|锁|scene|body|wound|lock/i },
    { fact: "officer.time", words: /时间|几点|停电|time|when|power/i },
    { fact: "officer.rule", words: /指认|抓|证据|accuse|arrest|evidence|proof/i },
  ],
};
/** The input actions that pick a written question, in order. */
export const CHOICES = ["ask1", "ask2", "ask3"];
/** What proves each part of the case against the one who did it. */
export const PROOF = { presence: ["umbrella", "gao.tape"], alibi: ["scale"], motive: ["pledge", "song.pledge"] } as const satisfies Record<string, readonly Fact[]>;
export type Part = keyof typeof PROOF;
export const PARTS = Object.keys(PROOF) as Part[];
export const SUSPECTS = ["mei", "song", "gao"] as const;

/** `found` has a bit per FACTS entry; `ending` is "", "solved", "wrong" or "thin". */
export const Case = defineResource("Case", { found: u32(0), latest: str(32, ""), latestTick: u32(0), ending: str(16, ""), accused: str(16, ""), entered: bool(false) });

const bit = (fact: Fact) => 2 ** FACTS.indexOf(fact);
export const knows = (found: number, fact: Fact) => Math.floor(found / bit(fact)) % 2 === 1;
export const foundOf = (found: number) => FACTS.filter((f) => knows(found, f));

/** Writes a fact down, once. The caller lists Case among its writes. */
export function learn(world: World, fact: Fact): void {
  const c = must(world.resource(Case));
  if (knows(c.found, fact)) return;
  c.found += bit(fact);
  c.latest = fact;
  c.latestTick = world.tick;
}

export function accuse(world: World, who: string, proof: Partial<Record<Part, string>>): void {
  const c = must(world.resource(Case));
  const holds = PARTS.every((p) => (PROOF[p] as readonly string[]).includes(proof[p] ?? "") && knows(c.found, proof[p] as Fact));
  c.accused = who;
  c.ending = who !== "song" ? "wrong" : holds ? "solved" : "thin";
}
