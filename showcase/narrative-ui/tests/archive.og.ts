import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, type DrawnDump, OPEN, STUDY_SEEN, type UiDump, drawn, elementWithText, press, texts } from "./study.ts";

describe("the archive's catalogue", () => {
  test("evidence rows are read by handle across the archive's tables, a revision keeps every handle, a forgery is refused by its field and a struck row is missing", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the archive tables are read", "evidence filed in the folio"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...OPEN,
        // The cooked tables: the ledger, the sanctum note, the key's one trace, the vault's ledger.
        "0.20:expect:state:ledgerBearing==12",
        "0.20:expect:state:sanctumBearing==3",
        "0.20:expect:state:keyTraces==1",
        "0.20:expect:state:vaultHolds==12",
        "0.20:expect:state:iconOk==1",
        "0.20:expect:state:nameOk==1",
        "0.20:expect:state:evidenceMissing==0",
        "0.20:expect:state:evidenceRows==10",
        // Re-catalogued in reverse with new bearings: the dossier's sanctum handle reads the new row.
        "0.30:revise",
        "0.40:expect:state:revisions==1",
        "0.40:expect:state:sameHandle==1",
        "0.40:expect:state:ledgerBearing==15",
        "0.40:expect:state:sanctumBearing==4",
        "0.40:expect:state:vaultHolds==15",
        // Words in a number field: refused, naming the field; the revised catalogue kept.
        "0.50:forge",
        "0.60:expect:state:forgeriesRefused==1",
        "0.60:expect:state:refusedField==1",
        "0.60:expect:state:ledgerBearing==15",
        "0.60:expect:state:evidenceRows==10",
        // The revised table still files what the story hands over.
        ...press(0.65, "Digit1"),
        ...press(1.15, "Digit1"),
        "1.60:expect:state:clueCount==2",
        ...press(1.65, "KeyJ"),
        "1.80:expect:state:drawerOpen==1",
        "1.80:dump_ui:clues.json",
        "1.82:dump_drawn:drawn.json",
        "1.82:screenshot:catalogue.png",
        // The sanctum's note struck: the dossier's proof is what og.table.missing lists.
        "1.90:strike",
        "2.00:expect:state:evidenceMissing==1",
        "2.00:expect:state:evidenceRows==9",
        "2.05:quit",
      ].join(";"),
    });
    expect(run.hashes.length).toBe(2);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const clues = texts(run.json<UiDump>("clues.json"));
    expect(clues, "the ledger's row").toContain("Smudged Margin Ink");
    expect(clues, "the archive its trace names, by the archives table's text").toContain("Filed from The Lower Vault");
    // The study is drawn behind the folio, and the folio sits on the end side.
    expect(drawn(run.json<DrawnDump>("drawn.json")).length, "the study drawn").toBeGreaterThanOrEqual(STUDY_SEEN);
    const heading = elementWithText(run.json<UiDump>("clues.json"), "Inspector's Folio");
    expect(heading?.x ?? 0, "the folio on the end side").toBeGreaterThan(640);
    run.frame("catalogue.png", () => {
      const px = run.pixels("catalogue.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });
});
