import { defineSystem, og, type World } from "@origingame/engine";
import { ARTIFACT_WAX, Investigation, NODE_CHOICES, STUDY_CONSTANTS, StudyChoice, popcount } from "./state.ts";

export interface FlowChoiceSnapshot {
  readonly index: number;
  readonly text: string;
  readonly enabled: boolean;
}

export interface FlowSnapshot {
  readonly node: string;
  readonly held: boolean;
  readonly windowOpen: boolean;
  readonly choices: readonly FlowChoiceSnapshot[];
}

export function defineStudyInputs(world: World): void {
  og.input.defineAction(world, { name: "choice1", label: "Choice 1", actionMap: "gameplay", bindings: [{ control: "Digit1" }] });
  og.input.defineAction(world, { name: "choice2", label: "Choice 2", actionMap: "gameplay", bindings: [{ control: "Digit2" }] });
  og.input.defineAction(world, { name: "journal", label: "Journal", actionMap: "gameplay", bindings: [{ control: "KeyJ" }] });
  og.input.defineAction(world, { name: "locale_cycle", label: "Language", actionMap: "gameplay", bindings: [{ control: "KeyL" }] });
}

/**
 * Loads the study dialogue and boots og.flow directly in GameDesc.start
 * (zero tick-boundary dummy commands).
 */
export function startStudyStory(world: World): void {
  const story = og.story.load(world, "base/story/study");
  if (!story.ok) throw new Error(story.reason);

  const loaded = og.flow.load(world, story.value.name);
  if (!loaded.ok) throw new Error(loaded.reason);

  const started = og.flow.start(world, { dialogue: story.value.name });
  if (!started.ok) throw new Error(started.reason);

  const inv = world.resource(Investigation);
  if (inv.ok) {
    inv.value.flowEntity = started.value;
    inv.value.currentNode = "arrival";
    inv.value.lastChoice = "";
    inv.value.rapport = STUDY_CONSTANTS.initialRapport;
    inv.value.maxRapport = STUDY_CONSTANTS.maxRapport;
    inv.value.clueMask = 0;
    inv.value.clueCount = 0;
    inv.value.artifactMask = ARTIFACT_WAX;
    inv.value.artifactCount = popcount(ARTIFACT_WAX);
    inv.value.choicesTaken = 0;
    inv.value.endingsReached = 0;
  }
}

/** Submit a deterministic dialogue choice intent from UI or keyboard input. */
export function sendChoice(world: World, index: number): void {
  og.input.intent(world, StudyChoice, { index });
}

/** Pure world reader for useRead in hud.tsx (0-FFI on idle ticks). */
export function readFlowSnapshot(world: World): FlowSnapshot {
  const inv = world.resource(Investigation);
  if (!inv.ok || inv.value.flowEntity === 0) {
    return { node: "arrival", held: false, windowOpen: false, choices: [] };
  }
  const view = og.flow.view(world, inv.value.flowEntity);
  if (!view) {
    return { node: inv.value.currentNode, held: false, windowOpen: false, choices: [] };
  }
  const windowOpen = view.window !== null && !view.window.locked;
  return {
    node: view.node || inv.value.currentNode,
    held: view.held,
    windowOpen,
    choices: view.choices.map((c) => ({ index: c.index, text: c.text, enabled: c.enabled })),
  };
}

/**
 * Advances the active og.flow conversation on deterministic player choice intents
 * and records discovered clues, artifacts, and rapport on Investigation.
 */
export const StudyStory = defineSystem(
  "StudyStory",
  {
    reads: [StudyChoice, og.FlowSegment, og.FlowChoice],
    access: {
      resourcesWrite: [Investigation],
    },
  },
  (_q, _time, world) => {
    const invRes = world.resource(Investigation);
    if (!invRes.ok) return;
    const inv = invRes.value;

    // Update active beat when og.flow enters a new segment.
    for (const seg of world.events(og.FlowSegment)) {
      if (seg.node) {
        inv.currentNode = seg.node;
        if (seg.node === "reckoning") {
          inv.endingsReached += 1;
        }
      }
    }

    // Apply deterministic clue, artifact, and trust updates when og.flow takes a choice.
    for (const chosen of world.events(og.FlowChoice)) {
      const nodeChoices = NODE_CHOICES[chosen.node] ?? [];
      const meta = nodeChoices[chosen.index];
      if (!meta) continue;

      inv.lastChoice = meta.id;
      inv.choicesTaken += 1;
      const nextRapport = Math.max(0, Math.min(inv.maxRapport, inv.rapport + meta.rapportDelta));
      inv.rapport = nextRapport;

      if (meta.addClue !== 0) {
        inv.clueMask = (inv.clueMask | meta.addClue) >>> 0;
        inv.clueCount = popcount(inv.clueMask);
      }
      if (meta.addArtifact !== 0) {
        inv.artifactMask = (inv.artifactMask | meta.addArtifact) >>> 0;
        inv.artifactCount = popcount(inv.artifactMask);
      }
    }

    // Collect requested choice from UI intent or gameplay keyboard shortcut.
    let pick: number | null = null;
    for (const ev of world.events(StudyChoice)) {
      pick = ev.index;
    }
    if (pick === null) {
      if (og.input.isActionJustPressed(world, "choice1")) pick = 0;
      else if (og.input.isActionJustPressed(world, "choice2")) pick = 1;
    }

    if (pick !== null && inv.flowEntity !== 0) {
      const view = og.flow.view(world, inv.flowEntity);
      if (view && view.window !== null && !view.window.locked) {
        const match = view.choices.find((c) => c.index === pick && c.enabled);
        if (match) {
          og.flow.choose(world, inv.flowEntity, match.index);
        }
      }
    }
  },
);
