// The farm's server: the order board, the same for every farm on a day, and
// the ledger every farmer ships into. An order filled tells the shipper.
import { defineServer } from "@origingame/engine/server";
import contract from "../schemas/server.ts";
import db from "../schemas/db.ts";

/** The crops the board asks for, a day each in turn, and what an order of them pays. */
const ORDERS = [["parsnip", 4, 30], ["wheat", 6, 24], ["tomato", 3, 40], ["cauliflower", 2, 36], ["pumpkin", 2, 60], ["sunflower", 3, 50]] as const;
const orderOf = (day: number) => ORDERS[(day - 1) % ORDERS.length]!;
const key = (day: number) => `day-${day}`;

export default defineServer({
  contract,
  db,
  queries: {
    async "board.today"(ctx, input) {
      const [crop, count, reward] = orderOf(input.day);
      const row = await ctx.db.ledger.get(key(input.day));
      return { day: input.day, crop, count, reward, shipped: row?.shipped ?? 0 };
    },
    async "ledger.total"(ctx) {
      const rows = await ctx.db.ledger.withIndex("by_day").order("desc").take(365);
      return { days: rows.length, shipped: rows.reduce((n, r) => n + r.shipped, 0), filled: rows.filter((r) => r.filled).length };
    },
  },
  mutations: {
    async "ledger.ship"(ctx, input) {
      const [crop, count, reward] = orderOf(input.day);
      const row = (await ctx.db.ledger.get(key(input.day))) ?? { id: key(input.day), day: input.day, shipped: 0, filled: false, by: "" };
      const shipped = Math.min(count, row.shipped + (input.crop === crop ? input.count : 0));
      const filled = !row.filled && shipped >= count;
      await ctx.db.ledger.upsert({ ...row, shipped, filled: row.filled || filled, by: filled ? ctx.player.id : row.by });
      if (filled) ctx.notify(ctx.player.id, "order.filled", { day: input.day, reward });
      return { day: input.day, shipped, filled, reward: filled ? reward : 0 };
    },
  },
  actions: {
    async "ledger.report"(ctx) {
      return await ctx.runQuery("ledger.total", {});
    },
  },
});
