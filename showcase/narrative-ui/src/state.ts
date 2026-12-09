import { defineEvent, defineResource, Entity, str, u32 } from "@origingame/engine";

export const STUDY_CONSTANTS = Object.freeze({
  initialRapport: 50,
  maxRapport: 100,
  totalClues: 4,
});

/** The case as the game keeps it: where the flow stands, Solen's trust and what the folio holds. */
export const Investigation = defineResource("Investigation", {
  flowEntity: Entity(),
  currentNode: str(32, "arrival"),
  lastChoice: str(32, ""),
  rapport: u32(STUDY_CONSTANTS.initialRapport),
  maxRapport: u32(STUDY_CONSTANTS.maxRapport),
  clueMask: u32(0),
  clueCount: u32(0),
  artifactMask: u32(0),
  artifactCount: u32(0),
  noteMask: u32(0),
  choicesTaken: u32(0),
  endingsReached: u32(0),
});

/** A dialogue choice the player made, sent through og.input.intent. */
export const StudyChoice = defineEvent("StudyChoice", {
  index: u32(),
});

/** A request from the UI that changes the world (sent through og.input.intent): what, and its argument. */
export const StudyRequest = defineEvent("StudyRequest", {
  action: str(24),
  value: str(64),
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
