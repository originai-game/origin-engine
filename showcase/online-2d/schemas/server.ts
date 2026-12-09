// What the farm asks its server (server/main.ts): the day's order on the
// board, the shared ledger of shipments, and a notice when an order is filled.
import { action, defineContract, mutation, notice, query, s } from "@origingame/engine/schema";

export default defineContract({
  queries: {
    "board.today": query({
      input: { day: s.u32({ min: 1 }) },
      output: { day: s.u32(), crop: s.str({ max: 24 }), count: s.u32(), reward: s.u32(), shipped: s.u32() },
    }),
    "ledger.total": query({
      input: {},
      output: { days: s.u32(), shipped: s.u32(), filled: s.u32() },
    }),
  },
  mutations: {
    "ledger.ship": mutation({
      input: { day: s.u32({ min: 1 }), crop: s.str({ min: 1, max: 24 }), count: s.u32({ min: 1, max: 999 }) },
      output: { day: s.u32(), shipped: s.u32(), filled: s.bool(), reward: s.u32() },
    }),
  },
  actions: {
    "ledger.report": action({
      input: {},
      output: { days: s.u32(), shipped: s.u32(), filled: s.u32() },
    }),
  },
  notices: {
    "order.filled": notice({ day: s.u32(), reward: s.u32() }),
  },
});
