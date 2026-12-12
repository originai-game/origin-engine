// The yard. The merchant's stall opens the shop on the visitor's screen:
// seeds bought there and crops sold back are one-tick orders the farm
// applies; his greeting is asked of the host's mind, and without one he
// says his own line. The well fills the can, the chest takes the bag's
// crops, and the mailbox's board (the game's server) takes the day's order.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

const key = (at: number, code: string, hold = 0.05) => `${at}:key_down:${code};${at + hold}:key_up:${code}`;

interface UiDump { surface: { width: number; height: number }; elements: { id: string; name?: string; text?: string; role?: string; x: number; y: number; width: number; height: number }[] }

test("the merchant buys a crop and sells seeds through his shop at the table's prices; with no mind to ask he greets in his own words", async () => {
  const run = await runPlaytest({
    size: "960x540",
    runs: 2,
    commands: [
      "0:show:playing",
      // A ripe crop from the west plot, then to the stall.
      key(0.3, "KeyA", 1.83), key(2.3, "Space"), "2.45:expect:state:crops0==1",
      "2.5:teleport:farmer-0:21.08,22.5", key(2.7, "KeyE"), "2.9:expect:state:visits==1", "2.9:expect:state:focus0==4",
      // Sold for its worth (12), then a packet of parsnip seeds bought for 2.
      "3.0:ui:activate:#sell-0", "3.2:expect:state:shopSold==1", "3.2:expect:state:crops0==0", "3.2:expect:state:coins0==32",
      "3.3:ui:activate:#buy-0", "3.5:expect:state:shopBought==1", "3.5:expect:state:coins0==30",
      "3.6:screenshot:shop.png", "3.6:dump_ui:shop.json",
      "3.7:ui:activate:#bag-pumpkin", "3.9:dump_ui:preview.json", "3.9:expect:state:coins0==30", "3.9:expect:state:shopBought==1",
      "4:quit",
    ].join(";"),
    invariants: ["state:coins0>=0", "state:seated==1"],
    require: ["crops are sold to the merchant", "seeds are bought from the merchant", "the merchant is asked for a greeting", "the merchant greets in his own words when no mind answers"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0], "the shop trades the same on a replay").toBe(run.hashes[1]);
  const ui = run.json<UiDump>("shop.json");
  expect(ui.elements.find((e) => e.id === "bag-parsnip")?.name).toBe("Parsnip seeds × 7");
  const preview = run.json<UiDump>("preview.json");
  expect(preview.elements.some((e) => e.text === "Days to grow: 3 · Sells for 20 coins"), "inspecting an unowned seed shows the crop's maturity and value without buying").toBe(true);
  // The row reads its trade to a screen reader and draws the name and the price apart.
  expect(ui.elements.some((e) => e.id === "buy-0" && (e.name ?? "").includes("Buy Parsnip seeds for 2")), "the shop lists its seeds at the table's prices").toBe(true);
  // The shop's buy button stands on screen.
  const buy = ui.elements.find((e) => e.id === "buy-0");
  expect(buy, "the shop shows its first seed's button").toBeDefined();
  expect(buy!.x >= 0 && buy!.y >= 0 && buy!.x + buy!.width <= ui.surface.width && buy!.y + buy!.height <= ui.surface.height && buy!.width > 0, "the button is inside the window").toBe(true);
  run.frame("shop.png", () => expect([run.png("shop.png").width, run.png("shop.png").height]).toEqual([960, 540]));
});

test("the mailbox takes only the remaining parsnips, even if delivery is repeated", async () => {
  const run = await runPlaytest({
    // The server retains completed orders across replays of the same farm.
    runs: 1,
    commands: [
      "0:show:playing",
      // Five ripe parsnips along the west plot's diagonal. Today's order wants four.
      ...Array.from({ length: 5 }, (_, i) => [
        `${0.2 + i * 0.3}:teleport:farmer-0:${17.5 - i},${24 - i}`, key(0.3 + i * 0.3, "Space"),
      ]).flat(),
      "1.7:expect:state:crops0==5",
      "1.8:teleport:farmer-0:24.8,24", key(2, "KeyE"), "4.5:expect:state:orderCount==4",
      "4.6:ui:activate:#mail-confirm", "4.9:expect:state:orderShipped==4", "4.9:expect:state:crops0==1",
      "5:deliver", "5.3:expect:state:orderShipped==4", "5.3:expect:state:crops0==1",
      "7:expect:state:coins0==50", key(7.1, "KeyE"), "7.6:dump_ui:filled.json", "7.7:quit",
    ].join(";"),
    require: ["crops are shipped to the order board", "a filled order pays its reward"],
    budget: budget("lights-2d"),
  });
  const board = run.json<UiDump>("filled.json");
  expect(board.elements.some((e) => e.id === "board")).toBe(true);
  expect(board.elements.some((e) => e.text === "Order filled")).toBe(true);
  expect(board.elements.some((e) => e.id === "mail-confirm")).toBe(false);
});

test("the well fills the can, the chest takes the crops, and the board takes the day's order", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "0:show:playing",
      // Harvest two ripe crops at the west plot's edge, pouring once on the way.
      key(0.3, "KeyA", 1.83), key(2.3, "Space"), key(2.6, "Space"), key(2.9, "Space"),
      "3.1:expect:state:crops0==1", "3.1:expect:state:pours0==5",
      // To the well, and fill the can.
      "3.2:teleport:farmer-0:24.4,20.9", key(3.4, "KeyE"), "3.6:expect:state:pours0==6", "3.6:expect:state:fills==1",
      // The chest takes the bag's crops.
      "3.7:teleport:farmer-0:28.4,16.3", key(3.9, "KeyE"), "4.1:expect:state:crops0==0", "4.1:expect:state:chest==1",
      // The mailbox: the board answers with the day's order.
      "4.2:teleport:farmer-0:24.8,24.0", key(4.4, "KeyE"), "7:expect:state:serverRefused==0", "7:expect:state:used0==2", "7:expect:state:serverPending==0", "7:expect:state:orderDay==1", "7:expect:state:orderCount==4",
      "7.1:quit",
    ].join(";"),
    invariants: ["state:pours0<=6"],
    require: ["the well fills a can", "crops go in the farm chest", "the order board answers"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
});
