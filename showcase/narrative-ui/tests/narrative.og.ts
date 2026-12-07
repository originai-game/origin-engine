import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface GetDump<T> {
  value: T;
}

interface InvestigationDump {
  currentNode: string;
  choicesTaken: number;
  lastChoice: string;
  rapport: number;
  clueCount: number;
  artifactCount: number;
  endingsReached: number;
}

interface UiDump {
  elements: { id?: string; name?: string; text?: string; role?: string }[];
}

function hasText(ui: UiDump, needle: string): boolean {
  return ui.elements.some((el) => (el.text ?? "").includes(needle) || (el.name ?? "").includes(needle));
}

describe("The Archivist's Study narrative UI showcase", () => {
  test("boots og.flow directly, updates ECS clues and trust deterministically, reflects state in journal drawer, and switches to RTL Arabic and Simplified Chinese", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:rapport>=0", "state:rapport<=100"],
      commands: [
        "0.02:shell_show:playing",
        // Opening segment opens choices at flow.open (0.05s) and holds at flow.hold (0.15s).
        "0.2:expect:state:flowNode==arrival",
        "0.2:expect:state:windowOpen==1",
        "0.2:expect:state:held==1",
        "0.2:expect:state:choiceCount==2",
        "0.2:expect:state:rapport==50",
        "0.2:expect:state:clueCount==0",
        "0.2:expect:state:locale==en",
        "0.2:expect:state:direction==ltr",
        // Pick first opening choice ("inspect_ledger") via gameplay input action.
        "0.25:key_down:Digit1",
        "0.3:key_up:Digit1",
        // Ledger segment holds with choices open; open the journal drawer to verify ECS clue projection.
        "0.52:expect:state:flowNode==ledger",
        "0.52:expect:state:clueCount==1",
        "0.52:expect:state:rapport==60",
        "0.54:ui:activate:#toggle-journal",
        "0.6:expect:state:drawerOpen==1",
        "0.6:get:Investigation:after-ledger.json",
        "0.6:dump_ui:journal-clues.json",
        // Pick "share_cipher" directly via pointer click on the Conversation reply option.
        "0.65:move_to_text:Place the margin cipher",
        "0.68:touch_start",
        "0.72:touch_end",
        // Reckoning segment holds with updated trust, clues, and newly unlocked brass vault key.
        "0.95:expect:state:flowNode==reckoning",
        "0.95:expect:state:clueCount==2",
        "0.95:expect:state:artifactCount==2",
        "0.95:expect:state:rapport==80",
        "0.95:expect:state:endingsReached==1",
        // Switch journal tab to Artifacts and verify ECS artifact reflects in UI.
        "0.98:move_to_text:Artifacts",
        "1.00:touch_start",
        "1.02:touch_end",
        "1.08:expect:state:activeTab==artifacts",
        "1.08:get:Investigation:reckoning.json",
        "1.08:dump_ui:journal-artifacts.json",
        // Live locale switch to Arabic (RTL).
        "1.14:ui:activate:#locale-ar",
        "1.20:expect:state:locale==ar",
        "1.20:expect:state:direction==rtl",
        "1.20:dump_ui:arabic.json",
        // Live locale switch to Simplified Chinese (LTR).
        "1.26:ui:activate:#locale-zh-CN",
        "1.32:expect:state:locale==zh-CN",
        "1.32:expect:state:direction==ltr",
        "1.32:dump_ui:chinese.json",
        "1.36:quit",
      ].join(";"),
    });

    const afterLedger = run.json<GetDump<InvestigationDump>>("after-ledger.json").value;
    const reckoning = run.json<GetDump<InvestigationDump>>("reckoning.json").value;

    const cluesUi = run.json<UiDump>("journal-clues.json");
    const artifactsUi = run.json<UiDump>("journal-artifacts.json");
    const arabicUi = run.json<UiDump>("arabic.json");
    const chineseUi = run.json<UiDump>("chinese.json");

    expect(run.quit).toBe(true);
    expect(run.hashes[0], "narrative simulation is deterministic across replays").toBe(run.hashes[1]);

    // Choice 1 updated ECS clue & trust state and reflected inside the Scroll journal drawer.
    expect(afterLedger.currentNode).toBe("ledger");
    expect(afterLedger.lastChoice).toBe("inspect_ledger");
    expect(afterLedger.clueCount).toBe(1);
    expect(afterLedger.rapport).toBe(60);
    expect(hasText(cluesUi, "Smudged Margin Ink"), "journal drawer renders discovered ECS clue").toBe(true);

    // Choice 2 advanced to reckoning, unlocked Brass Vault Key, and updated Artifacts tab.
    expect(reckoning.currentNode).toBe("reckoning");
    expect(reckoning.lastChoice).toBe("share_cipher");
    expect(reckoning.choicesTaken).toBe(2);
    expect(reckoning.rapport).toBe(80);
    expect(reckoning.clueCount).toBe(2);
    expect(reckoning.artifactCount).toBe(2);
    expect(hasText(artifactsUi, "Brass Vault Key"), "artifacts tab renders unlocked ECS artifact").toBe(true);

    // Live Arabic RTL switch rendered Arabic copy.
    expect(hasText(arabicUi, "ملف المفتش"), "Arabic RTL journal header rendered").toBe(true);
    expect(hasText(arabicUi, "مفتاح الخزينة النحاسي"), "Arabic RTL artifact rendered").toBe(true);

    // Live Simplified Chinese switch rendered zh-CN copy.
    expect(hasText(chineseUi, "督察案卷夹"), "Simplified Chinese journal header rendered").toBe(true);
    expect(hasText(chineseUi, "黄铜密库钥匙"), "Simplified Chinese artifact rendered").toBe(true);
  });
});
