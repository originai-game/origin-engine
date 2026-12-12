import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, type DrawnDump, OPEN, STUDY_SEEN, type UiDump, drawn, elementWithText, press, texts } from "./study.ts";

/** The texts in the row that holds a text: under the row, two levels up (the row, then its Text). */
function besides(ui: UiDump, text: string): string[] {
  const e = elementWithText(ui, text);
  if (!e) return [];
  const row = e.path.split("/").slice(0, -2).join("/");
  return ui.elements.filter((x) => x.path.startsWith(`${row}/`)).map((x) => x.text ?? "");
}

describe("the inspector's folio", () => {
  test("the folio files the evidence table's rows, the case map and the transcript", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: [...ALWAYS, "state:evidenceMissing==0", "state:evidenceRows==10"],
      require: ["evidence of every kind is filed", "evidence filed in the folio"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...OPEN,
        // What the inspector carries from the start: the signet and two notes.
        "0.20:expect:state:artifactCount==1",
        "0.20:expect:state:noteMask==3",
        "0.25:ui:activate:#inspect-lamp",
        ...press(0.4, "Digit1"),
        ...press(0.9, "Digit1"),
        "1.40:expect:state:clueCount==2",
        "1.40:expect:state:artifactCount==2",
        "1.40:expect:state:noteMask==7",
        // The folio opens on its key, then its tabs are picked by touch.
        ...press(1.45, "KeyJ"),
        "1.55:expect:state:drawerOpen==1",
        "1.55:expect:state:auditNew==0",
        "1.55:dump_ui:clues.json",
        "1.60:move_to_text:=Artifacts",
        "1.62:touch_start",
        "1.65:touch_end",
        "1.75:expect:state:activeTab==artifacts",
        "1.75:dump_ui:artifacts.json",
        "1.80:move_to_text:=Notes",
        "1.82:touch_start",
        "1.85:touch_end",
        "1.95:dump_ui:notes.json",
        "2.00:move_to_text:=Case Map",
        "2.02:touch_start",
        "2.05:touch_end",
        "2.15:dump_ui:map.json",
        "2.20:move_to_text:=Transcript",
        "2.22:touch_start",
        "2.25:touch_end",
        "2.35:dump_ui:transcript.json",
        "2.37:dump_drawn:drawn.json",
        "2.37:screenshot:folio.png",
        "2.45:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const clues = texts(run.json<UiDump>("clues.json"));
    expect(clues).toContain("Solen's Trust");
    expect(clues).toContain("80 / 100");
    expect(clues).toContain("2 clues of 4");
    expect(clues).toContain("Hear Solen's testimony");
    expect(clues).not.toContain("Case saved");
    expect(clues).not.toContain("The Archivist's Verdict");
    expect(clues.some((s) => s.includes("Inspector Vale"))).toBe(false);
    expect(clues, "the ledger clue's row").toContain("Smudged Margin Ink");
    expect(clues, "the cipher clue's row").toContain("Folded Margin Cipher");
    const artifacts = texts(run.json<UiDump>("artifacts.json"));
    expect(artifacts, "the carried signet").toContain("Inspector's Wax Signet");
    expect(artifacts, "the key Solen hands over").toContain("Brass Vault Key");
    expect(texts(run.json<UiDump>("notes.json")), "the lamp's note").toContain("The Lower Sanctum");
    const map = texts(run.json<UiDump>("map.json"));
    expect(map, "a reached node").toContain("The Archivist's Verdict");
    expect(map, "a node not reached").toContain("Not yet reached");
    expect(texts(run.json<UiDump>("transcript.json")).some((s) => s.includes("Place the margin cipher")), "the choice taken, in the transcript").toBe(true);
    // The study is drawn behind the folio, whose panel sits on the end side.
    expect(drawn(run.json<DrawnDump>("drawn.json")).length, "the study drawn").toBeGreaterThanOrEqual(STUDY_SEEN);
    expect(elementWithText(run.json<UiDump>("transcript.json"), "Inspector's Folio")?.x ?? 0, "the folio on the end side").toBeGreaterThan(640);
    run.frame("folio.png", () => {
      const px = run.pixels("folio.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });

  test("the folio's entries are one tab stop, picked by keys, pad and touch, and replay", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["evidence filed in the folio"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...OPEN,
        "0.20:gamepad:-",
        "0.30:dump_ui:replies.json",
        "0.35:gamepad:off",
        ...press(0.4, "Digit1"),
        ...press(0.9, "Digit1"),
        "1.40:expect:state:clueCount==2",
        // The folio opens with the focus on its first tab; nothing is picked yet.
        "1.41:move_to_text:=Journal",
        "1.44:touch_start",
        "1.47:touch_end",
        "1.55:expect:state:drawerOpen==1",
        // Tab enters the entries, End moves to the last, Enter picks it.
        ...press(1.60, "Tab"),
        ...press(1.66, "End"),
        ...press(1.72, "Enter"),
        "1.80:expect:state:selectedEntry==cipher",
        "1.80:expect:state:selectedBy==input",
        // The d-pad moves up to the first entry and A picks it.
        "1.82:gamepad:up",
        "1.84:gamepad:-",
        "1.86:gamepad:a",
        "1.88:gamepad:-",
        "1.94:expect:state:selectedEntry==ledger",
        "1.94:expect:state:selectedBy==input",
        "1.94:dump_ui:pad.json",
        "1.95:gamepad:off",
        // A touch on an entry picks it.
        "1.97:move_to_text:=Folded Margin Cipher",
        "1.99:touch_start",
        "2.01:touch_end",
        "2.10:expect:state:selectedEntry==cipher",
        "2.10:dump_ui:picked.json",
        "2.12:dump_drawn:drawn.json",
        "2.12:screenshot:picked.png",
        ...press(2.15, "Digit1"),
        "2.25:expect:state:flowNode==reckoning_trusted",
        ...press(2.30, "KeyJ"),
        "2.45:dump_ui:returned.json",
        "2.50:quit",
      ].join(";"),
    });
    expect(run.quit).toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    // The listbox announces its current selection, independently of the focus ring.
    const selection = (file: string) => run.json<UiDump>(file).elements.find((e) => e.role === "listbox" && e.id === "folio-entries")?.value;
    expect(selection("pad.json")).toBe("Smudged Margin Ink");
    expect(selection("picked.json")).toBe("Folded Margin Cipher");
    // With the pad in use, the key-only choices still show their key caps.
    const pad = run.json<UiDump>("pad.json");
    expect(pad.elements.some((e) => e.id === "choice-0")).toBe(false);
    const returned = run.json<UiDump>("returned.json");
    expect(besides(returned, "Reopen the inquiry from the study threshold."), "the reply's key cap").toContain("1");
    const replies = run.json<UiDump>("replies.json");
    expect(besides(replies, "Examine the torn ledger on the oak desk.")).toContain("1");
    expect(besides(replies, "Question Archivist Solen about the cracked vault seal.")).toContain("2");
    expect(texts(replies)).not.toContain("Choice 1");
    expect(texts(replies)).not.toContain("Choice 2");
    expect(texts(replies)).not.toContain("Language");
    expect(drawn(run.json<DrawnDump>("drawn.json")).length, "the study drawn").toBeGreaterThanOrEqual(STUDY_SEEN);
    run.frame("picked.png", () => {
      const px = run.pixels("picked.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });
});
