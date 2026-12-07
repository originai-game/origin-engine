import { defineComponent, defineEvent, defineResource, Entity, f32, str, u32 } from "@origingame/engine";

/** Bit flags for discovered clues in Investigation.clueMask. */
export const CLUE_LEDGER = 1 << 0;
export const CLUE_SEAL = 1 << 1;
export const CLUE_CIPHER = 1 << 2;
export const CLUE_OATH = 1 << 3;

/** Bit flags for carried artifacts in Investigation.artifactMask. */
export const ARTIFACT_WAX = 1 << 0;
export const ARTIFACT_KEY = 1 << 1;
export const ARTIFACT_RIBBON = 1 << 2;

export const STUDY_CONSTANTS = Object.freeze({
  initialRapport: 50,
  maxRapport: 100,
  highTrustThreshold: 60,
  totalClues: 4,
});

/** Ambient animated prop inside the 3D Archivist's Study. */
export const StudyProp = defineComponent("StudyProp", {
  baseY: f32(0),
  bobAmp: f32(0),
  bobSpeed: f32(1),
  spinSpeed: f32(0),
  phase: f32(0),
});

/** Simulation-owned narrative state (read by HUD via useResource, 0-FFI on idle ticks). */
export const Investigation = defineResource("Investigation", {
  flowEntity: Entity(),
  currentNode: str(32, "arrival"),
  lastChoice: str(32, ""),
  rapport: u32(STUDY_CONSTANTS.initialRapport),
  maxRapport: u32(STUDY_CONSTANTS.maxRapport),
  clueMask: u32(0),
  clueCount: u32(0),
  artifactMask: u32(ARTIFACT_WAX),
  artifactCount: u32(1),
  choicesTaken: u32(0),
  endingsReached: u32(0),
});

/** Deterministic player dialogue choice intent submitted via og.input.intent. */
export const StudyChoice = defineEvent("StudyChoice", {
  index: u32(),
});

export interface JournalEntryDef {
  readonly id: string;
  readonly bit: number;
  readonly titleKey: string;
  readonly bodyKey: string;
}

export const CLUE_ENTRIES: readonly JournalEntryDef[] = Object.freeze([
  Object.freeze({ id: "ledger", bit: CLUE_LEDGER, titleKey: "study.clue.ledger.title", bodyKey: "study.clue.ledger.body" }),
  Object.freeze({ id: "seal", bit: CLUE_SEAL, titleKey: "study.clue.seal.title", bodyKey: "study.clue.seal.body" }),
  Object.freeze({ id: "cipher", bit: CLUE_CIPHER, titleKey: "study.clue.cipher.title", bodyKey: "study.clue.cipher.body" }),
  Object.freeze({ id: "oath", bit: CLUE_OATH, titleKey: "study.clue.oath.title", bodyKey: "study.clue.oath.body" }),
]);

export const ARTIFACT_ENTRIES: readonly JournalEntryDef[] = Object.freeze([
  Object.freeze({ id: "wax", bit: ARTIFACT_WAX, titleKey: "study.artifact.wax.title", bodyKey: "study.artifact.wax.body" }),
  Object.freeze({ id: "key", bit: ARTIFACT_KEY, titleKey: "study.artifact.key.title", bodyKey: "study.artifact.key.body" }),
  Object.freeze({ id: "ribbon", bit: ARTIFACT_RIBBON, titleKey: "study.artifact.ribbon.title", bodyKey: "study.artifact.ribbon.body" }),
]);

export const NOTE_ENTRIES: readonly JournalEntryDef[] = Object.freeze([
  Object.freeze({ id: "solen", bit: 0, titleKey: "study.note.solen.title", bodyKey: "study.note.solen.body" }),
  Object.freeze({ id: "sanctum", bit: 0, titleKey: "study.note.sanctum.title", bodyKey: "study.note.sanctum.body" }),
  Object.freeze({ id: "verdict", bit: 0, titleKey: "study.note.verdict.title", bodyKey: "study.note.verdict.body" }),
]);

export interface ChoiceMeta {
  readonly id: string;
  readonly textKey: string;
  readonly tagKey: string;
  readonly tagTone: "accent" | "success" | "warn" | "info" | "gold";
  readonly rapportDelta: number;
  readonly addClue: number;
  readonly addArtifact: number;
}

export const NODE_CHOICES: Readonly<Record<string, readonly ChoiceMeta[]>> = Object.freeze({
  arrival: Object.freeze([
    Object.freeze({ id: "inspect_ledger", textKey: "story.choice.inspect_ledger", tagKey: "story.tag.clue", tagTone: "gold", rapportDelta: 10, addClue: CLUE_LEDGER, addArtifact: 0 }),
    Object.freeze({ id: "question_seal", textKey: "story.choice.question_seal", tagKey: "story.tag.trust", tagTone: "info", rapportDelta: 5, addClue: CLUE_SEAL, addArtifact: 0 }),
  ]),
  ledger: Object.freeze([
    Object.freeze({ id: "share_cipher", textKey: "story.choice.share_cipher", tagKey: "story.tag.trust", tagTone: "success", rapportDelta: 20, addClue: CLUE_CIPHER, addArtifact: ARTIFACT_KEY }),
    Object.freeze({ id: "pocket_cipher", textKey: "story.choice.pocket_cipher", tagKey: "story.tag.secret", tagTone: "warn", rapportDelta: -15, addClue: CLUE_CIPHER, addArtifact: ARTIFACT_RIBBON }),
  ]),
  seal: Object.freeze([
    Object.freeze({ id: "confront_solen", textKey: "story.choice.confront_solen", tagKey: "story.tag.secret", tagTone: "warn", rapportDelta: -10, addClue: CLUE_OATH, addArtifact: ARTIFACT_KEY }),
    Object.freeze({ id: "reassure_solen", textKey: "story.choice.reassure_solen", tagKey: "story.tag.trust", tagTone: "success", rapportDelta: 20, addClue: CLUE_OATH, addArtifact: ARTIFACT_RIBBON }),
  ]),
  reckoning: Object.freeze([
    Object.freeze({ id: "reopen", textKey: "story.choice.reopen", tagKey: "story.tag.replay", tagTone: "accent", rapportDelta: 0, addClue: 0, addArtifact: 0 }),
  ]),
});

export function popcount(mask: number): number {
  let n = mask >>> 0;
  let count = 0;
  while (n !== 0) {
    count += n & 1;
    n >>>= 1;
  }
  return count;
}
