// The goods table's record (content/goods/goods.ts): what a farm buys, grows
// and sells, one row each, read by src/goods.ts, src/crops.ts and the shop.
import { defineComponent, str, u32 } from "@origingame/engine/schema";

export const GoodRow = defineComponent("GoodRow", {
  /** How many one bag slot holds. */
  maxStack: u32(),
  /** Its name's string key (content/strings). */
  name: str(32),
  /** What the merchant asks for one, in coins; 0: not for sale. */
  price: u32(),
  /** What the merchant pays for one, in coins; 0: not bought. */
  worth: u32(),
  /** For a seed: the days of watering it takes to ripen; 0 for anything else. */
  days: u32(),
  /** For a seed: the row of what it grows into. */
  grows: str(24),
  /** The prop of base/props/props it shows as: a ripe crop. */
  art: str(24),
});
