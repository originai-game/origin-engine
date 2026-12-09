import { defineResource, defineSystem, Entity, og, str, u32, type World } from "@origingame/engine";
import { Investigation, StudyRequest } from "./state.ts";

/** The dialogue of Solen's testimony and barks (content/story/solen.ts). */
const SOLEN_DIALOGUE = "solen";
const VOICE = "base/audio/solen-voice";

/**
 * Solen's side of the case: who plays Solen, the conversation shown now (and the string key of
 * a line said outside the dialogue, so it reads in the current language), and what was said.
 */
export const Testimony = defineResource("Testimony", {
  solen: Entity(),
  conversation: u32(0),
  sayKey: str(48, ""),
  testimony: u32(0),
  testimonyEnded: u32(0),
  shown: u32(0),
  voiced: u32(0),
  barks: u32(0),
  lastBark: str(32, ""),
  responses: u32(0),
});

/** The response rules og.story.respond picks from, by what the case's facts say. */
const RULES = [
  { id: "evidence.trusting", concept: "evidence", criteria: [{ key: "trust", op: "min" as const, value: 60 }], response: "respond.evidence.trusting" },
  { id: "evidence.wary", concept: "evidence", criteria: [], response: "respond.evidence.wary" },
  { id: "lamp", concept: "lamp", criteria: [], response: "respond.lamp" },
];

/**
 * Loads Solen's dialogue, puts Solen behind the vault curtain, and sets the response rules
 * and Solen's idle chatter.
 */
export function startTestimony(world: World): void {
  const loaded = og.story.load(world, "base/story/solen");
  if (!loaded.ok) throw new Error(loaded.reason);
  og.story.setSaliency(world, "bestLeastRecentlyViewed");
  const solen = world.spawn({ name: "solen", position: { x: -1.25, y: 1.55, z: -1.9 } });
  if (!solen.ok) throw new Error(solen.reason);
  for (const rule of RULES) og.play.ruleAdd(world, rule);
  og.story.ambient(world, { entity: solen.value, topic: "idle", dialogue: SOLEN_DIALOGUE, everyTicks: 480, jitterTicks: 120 });
  const t = world.resource(Testimony);
  if (t.ok) t.value.solen = solen.value;
}

/**
 * Says the opening line in its wide shot, once the study's shots exist: a first line with a
 * shot said outside a system grants og.story the virtual cameras.
 */
export function sayWelcome(world: World): void {
  const t = world.resource(Testimony);
  if (!t.ok) return;
  const said = og.story.say(world, 0, {
    speaker: "narrator",
    text: og.i18n.t(world, "story.say.welcome", { name: og.story.get(world, "inspector") }),
    shot: "shot-study",
  });
  if (!said.ok) throw new Error(said.reason);
  t.value.conversation = said.value;
  t.value.sayKey = "story.say.welcome";
}

/** The line shown now, if any conversation of Solen's is showing one. */
export function readLine(world: World) {
  const t = world.resource(Testimony);
  if (!t.ok || t.value.conversation === 0) return null;
  const view = og.story.view(world, t.value.conversation);
  if (!view || view.ended || view.text === "") return null;
  return {
    conversation: view.conversation,
    seq: view.seq,
    key: view.key,
    text: t.value.sayKey === "" ? view.text : og.i18n.t(world, t.value.sayKey, { name: og.story.get(world, "inspector") }),
    speaker: view.speaker.name || view.speaker.id,
    speakerId: view.speaker.id,
    portrait: view.speaker.portrait,
    expression: view.speaker.expression,
    side: view.speaker.side,
    shot: view.shot,
    voice: view.voice,
    voiceTicks: view.voiceTicks,
    voiceTicksLeft: view.voiceTicksLeft,
  };
}

/** What Solen is barking now, for the bubble over the vault curtain. */
export function readBark(world: World) {
  const t = world.resource(Testimony);
  if (!t.ok) return null;
  const bark = og.story.barks(world).find((b) => b.entity === t.value.solen);
  return bark ? { text: bark.text, ticksLeft: bark.ticksLeft, bark: bark.bark } : null;
}

/** Solen's testimony lines once heard, for the transcript. */
function readTestimonyBacklog(world: World) {
  const t = world.resource(Testimony);
  return t.ok && t.value.testimony !== 0 ? og.story.history(world, t.value.testimony) : [];
}

function sayAside(world: World, t: { conversation: number; sayKey: string; solen: Entity; responses: number }, concept: string, shot: string): void {
  const key = og.story.respond(world, t.solen, concept);
  og.assert.always(key !== null, "every concept Solen is asked about has a rule", { concept });
  if (key === null) return;
  const said = og.story.say(world, 0, { speaker: "solen", text: og.i18n.t(world, key), voice: VOICE, shot, cast: { solen: t.solen } });
  if (!said.ok) return;
  t.conversation = said.value;
  t.sayKey = key;
  t.responses += 1;
  og.assert.reachable("Solen answers by a response rule", { concept, key });
}

/**
 * Runs Solen's side: starts the testimony when the flow reaches a verdict, moves lines on when
 * the player continues, barks at new evidence, answers inspections and the opened folio with
 * rule responses, and tells the mix when Solen speaks.
 */
export const SolenTestimony = defineSystem(
  "SolenTestimony",
  {
    reads: [og.FlowSegment, og.FlowInspected, og.StoryEvent, og.DialogueShown, og.DialogueEnded, og.BarkSaid, StudyRequest],
    access: { resources: [Investigation], resourcesWrite: [Testimony] },
  },
  (_q, _time, world) => {
    const res = world.resource(Testimony);
    const inv = world.resource(Investigation);
    if (!res.ok || !inv.ok) return;
    const t = res.value;

    og.story.set(world, "clues", inv.value.clueCount);
    og.play.factSet(world, t.solen, "trust", inv.value.rapport);

    for (const seg of world.events(og.FlowSegment)) {
      if (!seg.node.startsWith("reckoning")) continue;
      const node = seg.node === "reckoning_trusted" ? "testimony_trusted" : "testimony_guarded";
      if (t.testimony !== 0) og.story.stop(world, t.testimony);
      const started = og.story.start(world, { dialogue: SOLEN_DIALOGUE, node, cast: { solen: t.solen } });
      og.assert.always(started.ok, "Solen's testimony starts", { node, reason: started.ok ? "" : started.reason });
      if (!started.ok) continue;
      t.testimony = started.value;
      t.conversation = started.value;
      t.sayKey = "";
    }

    for (const ev of world.events(og.StoryEvent)) {
      if (ev.name === "evidence") og.story.bark(world, { entity: t.solen, topic: "evidence", dialogue: SOLEN_DIALOGUE });
    }
    for (const ev of world.events(og.FlowInspected)) sayAside(world, t, ev.hotspot, "shot-solen");

    for (const ev of world.events(og.DialogueShown)) {
      if (ev.conversation !== t.conversation) continue;
      t.shown += 1;
      const view = og.story.view(world, ev.conversation);
      if (view && view.voiceTicks > 0) t.voiced += 1;
      og.assert.sometimes(view !== null && view.voiceTicks > 0, "a line is voiced", { key: view?.key ?? "" });
    }
    for (const ev of world.events(og.DialogueEnded)) {
      if (ev.conversation === t.testimony) {
        t.testimonyEnded = t.testimony;
        og.assert.reachable("Solen's testimony is heard to its end", {});
      }
    }
    for (const ev of world.events(og.BarkSaid)) {
      if (ev.entity !== t.solen) continue;
      t.barks += 1;
      t.lastBark = ev.bark;
      og.assert.reachable("Solen barks", { bark: ev.bark });
    }

    let advance = og.input.isActionJustPressed(world, "advance");
    for (const req of world.events(StudyRequest)) {
      if (req.action === "advance") advance = true;
      else if (req.action === "journal") {
        const line = og.story.respond(world, t.solen, "evidence");
        if (line !== null) og.story.sayBark(world, t.solen, og.i18n.t(world, line), 150);
      } else if (req.action === "inspector" && req.value !== "") og.story.set(world, "inspector", req.value);
    }
    if (advance && t.conversation !== 0) {
      const view = og.story.view(world, t.conversation);
      if (view && !view.ended && view.choices.length === 0) og.story.advance(world, t.conversation);
    }
  },
);

/** Testimony facts for tests. */
export function testimonyFacts(world: World) {
  const t = world.resource(Testimony);
  const story = world.resource(og.Story);
  const line = readLine(world);
  return {
    lineKey: line ? line.key || "said" : "",
    lineSpeaker: line ? line.speakerId : "",
    lineShot: line ? line.shot : "",
    lineExpression: line ? line.expression : "",
    lineVoiceTicks: line ? line.voiceTicks : 0,
    linesShown: t.ok ? t.value.shown : 0,
    linesVoiced: t.ok ? t.value.voiced : 0,
    testimonyHeard: t.ok && t.value.testimonyEnded !== 0 ? 1 : 0,
    testimonyBacklog: readTestimonyBacklog(world).length,
    barks: t.ok ? t.value.barks : 0,
    lastBark: t.ok ? t.value.lastBark : "",
    barkShowing: readBark(world)?.bark ?? "",
    responses: t.ok ? t.value.responses : 0,
    storyLines: story.ok ? story.value.lines : 0,
    conversations: og.story.conversations(world).length,
  };
}
