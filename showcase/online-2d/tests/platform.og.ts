// The farm on a scripted platform (PlaytestDesc.platform): who plays and
// their friends and invites, the store's seed pack bought after a cancelled
// try (its seeds and receipt are saved together), an invitation sent, the
// farm shared, a host notice arriving as a toast, and at dawn the harvest
// sent to the leaderboard, the best, the cloud record and an achievement.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface UiDump { elements: { name?: string; text?: string; role?: string; fontSize?: number; textLines?: [number, number, number, number][] }[] }

test("one free slot cannot take half a pack; a second slot delivers it without a restart", async () => {
  const run = await runPlaytest({
    platform: { products: [{ id: "seed-pack", title: "Seed pack" }] },
    commands: [
      "0:show:playing", "0.3:set:farmer-0.og.Container.slots=4", "0.4:pack",
      "0.8:expect:state:seeds0==10", "0.8:expect:state:bought==0",
      "0.9:set:farmer-0.og.Container.slots=5", "1.3:expect:state:seeds0==16",
      "1.3:expect:state:bought==1", "1.3:expect:state:savesAnswered==1", "1.4:quit",
    ].join(";"),
  });
  expect(run.quit).toBeTrue();
});

test("a delayed pack survives a failed write and an entitlement replay without doubling the seeds", async () => {
  const run = await runPlaytest({
    platform: {
      products: [{ id: "seed-pack", title: "Seed pack" }],
      outcomes: { "purchase.buy": ["pending"], "store.set": ["timeout", "ok"] },
    },
    commands: [
      "0:show:playing", "0.4:pack", "0.8:expect:state:bought==1", "0.8:expect:state:seeds0==16",
      "0.8:expect:state:savesAnswered==0", "0.9:menu",
      "1.5:expect:state:seeds0==16", "1.5:expect:state:savesAnswered==1", "1.6:menu",
      "2.3:expect:state:restores==1", "2.3:expect:state:seeds0==16", "2.3:expect:state:bought==1", "2.4:quit",
    ].join(";"),
    invariants: ["state:bought<=1", "state:seeds0<=16"],
  });
  expect(run.quit).toBeTrue();
});

test("the platform answers: a cancelled then completed seed pack, invites, a notice, and a dawn's harvest on the board", async () => {
  const key = (at: number, code: string, hold = 0.05) => `${at}:key_down:${code};${at + hold}:key_up:${code}`;
  const run = await runPlaytest({
    size: "960x540",
    runs: 2,
    platform: {
      products: [{ id: "seed-pack", title: "Seed pack" }],
      outcomes: { "purchase.buy": ["cancelled", "ok"] },
      player: { name: "风吹稻田里的守望者🌾丰收" },
      friends: [{ player: "p-ash", name: "Ash", online: true }],
      invites: [{ invite: "i-1", from: { player: "p-ash", name: "Ash" } }],
      notices: [{ kind: "invite", data: { invite: "i-2", from: { player: "p-rook", name: "Rook" } }, tick: 60 }],
    },
    commands: [
      "0:show:playing",
      "0.5:expect:state:named==1", "0.5:expect:state:friends==1", "0.5:expect:state:invites==1", "0.5:expect:state:products==1", "0.5:expect:state:canBuy==1",
      "0.6:pack", "0.9:expect:state:cancelled==1", "0.9:expect:state:seeds0==10",
      "1.0:pack", "1.3:expect:state:bought==1", "1.3:expect:state:seeds0==16",
      "1.4:invite:p-ash", "1.5:share", "1.8:expect:state:invited==1", "1.8:expect:state:shared==1", "1.8:expect:state:notices==1",
      "1.85:dump_ui:toast.json",
      // A harvest, then a night: the dawn sends it to the board, the best, the record and the achievements.
      key(1.9, "KeyA", 1.83), key(3.9, "Space"), "4.1:expect:state:harvested==1",
      "4.2:sleep", "4.8:expect:state:submitted==1", "4.8:expect:state:unlocked==1", "4.8:expect:state:best==1", "4.8:expect:state:around==1", "4.8:expect:state:mine==1", "4.8:expect:state:keys==2",
      // Another language for the HUD.
      "4.85:lang:zh-CN", "4.88:dump_ui:zh.json", "4.88:screenshot:zh.png",
      "4.9:quit",
    ].join(";"),
    invariants: ["state:bought<=1", "state:cancelled<=1"],
    require: ["a seed pack purchase is cancelled", "a seed pack is bought", "a platform notice arrives"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0], "the platform's answers land the same on a replay").toBe(run.hashes[1]);
  const ui = run.json<UiDump>("toast.json");
  expect(ui.elements.some((e) => (e.text ?? e.name ?? "").includes("A word from the platform")), "the notice shows as a toast").toBe(true);
  const zh = run.json<UiDump>("zh.json");
  const han = zh.elements.filter((e) => /[\u4e00-\u9fff]/.test(e.text ?? ""));
  expect(han.length, "the HUD speaks Chinese").toBeGreaterThan(0);
  expect(run.warnings.filter((w) => /font|glyph/i.test(w)), "every character has a face").toEqual([]);
  run.frame("zh.png", () => expect(run.png("zh.png").width).toBe(960));
  // Laid out in a face that has the glyphs: a hanzi advances a full em (a missing glyph's box about 0.6),
  // any other character a quarter em at least.
  for (const e of han) {
    const text = e.text ?? "";
    const n = text.match(/[\u4e00-\u9fff]/g)!.length;
    const em = e.fontSize ?? 0;
    const width = (e.textLines ?? []).reduce((w, l) => w + l[2], 0);
    expect(width, `"${text}" is laid out with Chinese glyphs`).toBeGreaterThanOrEqual(n * em * 0.95 + (text.length - n) * em * 0.25);
  }
});
