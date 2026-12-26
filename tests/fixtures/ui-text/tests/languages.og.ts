import { expect, test } from "bun:test";
import { runPlaytest, timeline, type At } from "@origingame/engine/playtest";
import { type UiDump, outside, press, texts } from "./dump.ts";

test("three languages switch at run time, with plurals, formats, a mirrored screen and an open wheel", async () => {
  const run = await runPlaytest({
    runs: 2,
    size: "1280x720",
    commands: timeline([
      [0.02, "show:playing"],
      [0.20, "expect:state:locale==en"],
      [0.20, "expect:state:clues==0 clues of 4"],
      [0.20, "expect:state:charter==Charter insured for £1,250,000.00 (1.3M)"],
      [0.25, "dump_ui:en.json"],
      ...press(0.3, "KeyL"),
      [0.40, "expect:state:locale==zh-CN"],
      [0.40, "expect:state:direction==ltr"],
      [0.45, "dump_ui:zh.json"],
      ...press(0.5, "KeyL"),
      [0.60, "expect:state:direction==rtl"],
      [0.60, "expect:state:clues==لا أدلة من 4"],
      ...press(0.7, "Digit1"),
      [0.80, "expect:state:clues==دليل واحد من 4"],
      ...press(0.9, "Digit1"),
      [1.00, "expect:state:clues==دليلان من 4"],
      [1.00, "dump_ui:ar.json"],
      [1.00, "screenshot:arabic.png"],
      [1.10, "key_down:KeyQ"],
      [1.40, "dump_ui:wheel.json"],
      ...press(1.45, "KeyL"),
      [1.70, "expect:state:clues==2 clues of 4"],
      [1.70, "dump_ui:english-wheel.json"],
      [1.75, "key_up:KeyQ"],
      [1.80, "quit"],
    ]),
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
  const dump = (name: string) => run.json<UiDump>(`${name}.json`);
  const journal = (name: string) => dump(name).elements.find((e) => e.id === "open-journal")!;
  expect(texts(dump("zh"))).toContain("案卷");
  expect(texts(dump("ar"))).toContain("السجل");
  expect(journal("en").x).toBeGreaterThan(640);
  expect(journal("ar").x + journal("ar").width).toBeLessThan(640);
  for (const label of ["السجل", "إعادة المشهد", "تخطي المشهد", "الإعدادات"]) expect(texts(dump("wheel"))).toContain(label);
  expect(texts(dump("english-wheel"))).toContain("Replay beat");
  expect(texts(dump("english-wheel"))).not.toContain("إعادة المشهد");
});

test("a long line wraps in every language, on a phone too, and none of it leaves the screen", async () => {
  for (const [size, width, height] of [["844x390", 844, 390], ["1280x720", 1280, 720]] as const) {
    const run = await runPlaytest({
      size,
      commands: timeline([
        [0.02, "show:playing"],
        [0.10, "ui:activate:#open-journal"],
        ...["en", "zh", "ar"].flatMap((name, i): At[] => [
          [0.3 + i, `dump_ui:journal-${name}.json`],
          [0.4 + i, "ui:activate:#close-journal"],
          [0.7 + i, `dump_ui:line-${name}.json`],
          [0.7 + i, `screenshot:line-${name}.png`],
          [0.8 + i, "ui:activate:#open-journal"],
          ...press(0.95 + i, "KeyL"),
        ]),
        [3.40, "quit"],
      ]),
    });
    for (const name of ["en", "zh", "ar"]) {
      const line = run.json<UiDump>(`line-${name}.json`);
      expect(outside(line, width, height), `${size}, ${name}`).toEqual([]);
      const spoken = line.elements.filter((e) => (e.text ?? "").includes("Vale")).at(-1);
      const speaker = line.elements.find((e) => ["Archivist Solen", "档案官索伦", "أمين الأرشيف سولين"].includes(e.text ?? ""));
      expect(spoken!.height, `${size}, ${name}: the line takes more than one row`).toBeGreaterThan(speaker!.height * 1.4);
      const journal = run.json<UiDump>(`journal-${name}.json`);
      const panel = journal.elements.find((e) => e.id === "entries")!;
      for (const e of journal.elements.filter((e) => e.text && e.path.includes("/entries/"))) {
        expect(e.x >= panel.x && e.x + e.width <= panel.x + panel.width, `${size}, ${name}: "${e.text}" inside the journal`).toBe(true);
      }
    }
  }
});
