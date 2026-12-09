// The farm server's tables: the ledger of what each day shipped against its order.
import { col, defineDatabase, index, table } from "@origingame/engine/schema";

export default defineDatabase({
  ledger: table(
    {
      id: col.str({ primaryKey: true, max: 16 }),
      day: col.u32(),
      shipped: col.u32({ default: 0 }),
      filled: col.bool({ default: false }),
      by: col.str({ max: 64, default: "" }),
    },
    [index("by_day", ["day", "id"])],
  ),
});
