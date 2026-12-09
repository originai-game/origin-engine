import { defineResource, defineSystem, og, str, type World } from "@origingame/engine";
import { Investigation, STUDY_CONSTANTS, StudyChoice, StudyRequest } from "./state.ts";

/** The study's flow dialogue (content/story/study.ts). */
const STUDY_DIALOGUE = "study";

/** Where "rewind" returns to: the flow checkpoint taken when the chapter began. */
export const ChapterBookmark = defineResource("ChapterBookmark", {
  node: str(32, ""),
  vars: str(256, ""),
});

export interface FlowChoiceSnapshot {
  readonly index: number;
  readonly text: string;
  readonly kind: string;
  readonly enabled: boolean;
}

export interface FlowSnapshot {
  readonly node: string;
  readonly held: boolean;
  readonly paused: boolean;
  readonly windowOpen: boolean;
  readonly choices: readonly FlowChoiceSnapshot[];
  readonly hotspots: readonly { readonly id: string; readonly label: string; readonly inspected: boolean }[];
}

/** Loads the study dialogue, starts its flow and its score. */
export function startStudyStory(world: World): void {
  const story = og.story.load(world, "base/story/study");
  if (!story.ok) throw new Error(story.reason);
  const loaded = og.flow.load(world, story.value.name);
  if (!loaded.ok) throw new Error(loaded.reason);
  const started = og.flow.start(world, { dialogue: story.value.name });
  if (!started.ok) throw new Error(started.reason);
  og.flow.setMusic(world, started.value, { sound: "base/audio/study-pad", volume: 0.6, fade: 1.5, duck: 0.5 });

  const inv = world.resource(Investigation);
  if (inv.ok) {
    inv.value.flowEntity = started.value;
    inv.value.currentNode = "arrival";
    inv.value.lastChoice = "";
    inv.value.rapport = STUDY_CONSTANTS.initialRapport;
    inv.value.maxRapport = STUDY_CONSTANTS.maxRapport;
    inv.value.choicesTaken = 0;
    inv.value.endingsReached = 0;
  }
}

export function flowEntity(world: World) {
  const inv = world.resource(Investigation);
  return inv.ok && inv.value.flowEntity !== 0 ? inv.value.flowEntity : null;
}

/** Sends a dialogue choice through og.input.intent (the recorded input path). */
export function sendChoice(world: World, index: number): void {
  og.input.intent(world, StudyChoice, { index });
}

/** Holds the flow on its frame while a menu covers the study. */
export function setFlowPaused(world: World, paused: boolean): void {
  const flow = flowEntity(world);
  if (flow === null) return;
  const view = og.flow.view(world, flow);
  if (!view || view.paused === paused) return;
  if (paused) og.flow.pause(world, flow);
  else og.flow.play(world, flow);
}

/** What the HUD draws of the flow. */
export function readFlowSnapshot(world: World): FlowSnapshot {
  const flow = flowEntity(world);
  const view = flow === null ? null : og.flow.view(world, flow);
  if (!view) return { node: "arrival", held: false, paused: false, windowOpen: false, choices: [], hotspots: [] };
  return {
    node: view.node,
    held: view.held,
    paused: view.paused,
    windowOpen: view.window !== null && !view.window.locked,
    choices: view.choices.map((c) => ({ index: c.index, text: c.text, kind: c.kind, enabled: c.enabled })),
    hotspots: view.hotspots.filter((h) => h.kind === "inspect").map((h) => ({ id: h.id, label: h.label, inspected: h.inspected })),
  };
}

/** The flow's backlog: captions spoken and choices taken. */
export function readTranscript(world: World) {
  const flow = flowEntity(world);
  return flow === null ? [] : og.flow.history(world, flow);
}

/** The flow's nodes laid out as a case map, each marked when the flow has reached it. */
export function readCaseMap(world: World) {
  const chart = og.flow.chart(world, STUDY_DIALOGUE);
  if (!chart.ok) return [];
  const reached = new Set(readTranscript(world).map((l) => l.node));
  const inv = world.resource(Investigation);
  if (inv.ok) reached.add(inv.value.currentNode);
  return chart.value.nodes.map((n) => ({ node: n.node, title: n.title, ending: n.ending, depth: n.depth, reached: reached.has(n.node) }));
}

/**
 * Paces the flow: takes the player's choices while a window is open, follows the nodes it
 * enters, keeps Investigation's trust in step with the dialogue's `trust`, and answers the
 * UI's skip (up to a beat's choices), replay, rewind and inspect requests.
 */
export const StudyStory = defineSystem(
  "StudyStory",
  {
    reads: [StudyChoice, StudyRequest, og.FlowSegment, og.FlowChoice, og.FlowChapter],
    access: { resourcesWrite: [Investigation, ChapterBookmark] },
  },
  (_q, _time, world) => {
    const invRes = world.resource(Investigation);
    const mark = world.resource(ChapterBookmark);
    if (!invRes.ok || !mark.ok) return;
    const inv = invRes.value;
    const flow = inv.flowEntity;
    if (flow === 0) return;

    for (const seg of world.events(og.FlowSegment)) {
      inv.currentNode = seg.node;
      if (seg.node.startsWith("reckoning")) {
        inv.endingsReached += 1;
        og.assert.reachable("the flow reaches a verdict", { node: seg.node });
      }
    }

    for (const ch of world.events(og.FlowChapter)) {
      const cp = og.flow.checkpoint(world, flow);
      if (cp.ok) {
        mark.value.node = cp.value.node;
        mark.value.vars = JSON.stringify(cp.value.vars);
        og.assert.reachable("a chapter checkpoint is taken", { chapter: ch.chapter });
      }
    }

    const graph = og.story.graph(world, STUDY_DIALOGUE);
    for (const chosen of world.events(og.FlowChoice)) {
      const node = graph.ok ? graph.value.find((n) => n.title === chosen.node) : undefined;
      inv.lastChoice = node?.choices[chosen.index]?.id ?? "";
      inv.choicesTaken += 1;
      og.assert.reachable("a flow choice is taken", { node: chosen.node, choice: inv.lastChoice });
    }

    const trust = og.story.get(world, "trust");
    if (typeof trust === "number") inv.rapport = Math.max(0, Math.min(inv.maxRapport, trust));
    og.assert.always(inv.rapport <= inv.maxRapport, "trust stays within its gauge", { rapport: inv.rapport });

    for (const req of world.events(StudyRequest)) {
      if (req.action === "skip" && og.flow.view(world, flow)?.window === null) og.flow.skip(world, flow);
      else if (req.action === "replay") og.flow.seek(world, flow, 0);
      else if (req.action === "inspect") og.flow.inspect(world, flow, req.value);
      else if (req.action === "rewind" && mark.value.node !== "") {
        og.flow.jump(world, flow, { node: mark.value.node, vars: JSON.parse(mark.value.vars) });
        og.assert.reachable("the flow rewinds to the chapter's checkpoint", { node: mark.value.node });
      }
    }
    const opening = og.flow.view(world, flow)?.window === null;
    if (opening && og.input.isActionJustPressed(world, "skip")) og.flow.skip(world, flow);
    if (og.input.isActionJustPressed(world, "replay")) og.flow.seek(world, flow, 0);

    let pick: number | null = null;
    for (const ev of world.events(StudyChoice)) pick = ev.index;
    if (pick === null) {
      if (og.input.isActionJustPressed(world, "choice1")) pick = 0;
      else if (og.input.isActionJustPressed(world, "choice2")) pick = 1;
    }
    if (pick !== null) {
      const view = og.flow.view(world, flow);
      const match = view && view.window !== null && !view.window.locked ? view.choices.find((c) => c.index === pick && c.enabled) : undefined;
      if (match) og.flow.choose(world, flow, match.index);
    }
  },
);

/** Flow facts for tests. */
export function storyFacts(world: World) {
  const inv = world.resource(Investigation);
  const flow = flowEntity(world);
  const view = flow === null ? null : og.flow.view(world, flow);
  const snap = readFlowSnapshot(world);
  return {
    node: inv.ok ? inv.value.currentNode : "",
    flowNode: snap.node,
    held: snap.held ? 1 : 0,
    flowPaused: snap.paused ? 1 : 0,
    flowSpeed: view ? view.speed : 0,
    flowTime: view ? Math.round(view.time * 100) / 100 : 0,
    windowOpen: snap.windowOpen ? 1 : 0,
    choiceCount: snap.choices.length,
    hotspots: snap.hotspots.filter((h) => !h.inspected).length,
    choicesTaken: inv.ok ? inv.value.choicesTaken : 0,
    lastChoice: inv.ok ? inv.value.lastChoice : "",
    rapport: inv.ok ? inv.value.rapport : 0,
    endingsReached: inv.ok ? inv.value.endingsReached : 0,
    chapter: view ? view.chapter : "",
    transcript: readTranscript(world).length,
    caseMapReached: readCaseMap(world).filter((n) => n.reached).length,
    caption: og.timeline.captions(world)[0]?.text.slice(0, 24) ?? "",
  };
}
