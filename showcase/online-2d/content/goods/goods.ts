import { file } from "@origingame/engine/author";

// What the farm deals in (src/schema/goods.ts): coins, each crop's seeds and the crop they grow into.
const seed = (id: string, price: number, days: number) => ({ id: `${id}_seeds`, values: { maxStack: 99, name: `goods.${id}_seeds`, price, worth: 0, days, grows: id, art: "parsnip_0" } });
const crop = (id: string, worth: number, art: string) => ({ id, values: { maxStack: 99, name: `goods.${id}`, price: 0, worth, days: 0, grows: "", art } });

export default file.table({ record: "GoodRow", rows: [
  { id: "coin", values: { maxStack: 9999, name: "goods.coin", price: 0, worth: 0, days: 0, grows: "", art: "" } },
  seed("parsnip", 2, 1), crop("parsnip", 5, "parsnip_2"),
  seed("wheat", 1, 1), crop("wheat", 3, "wheat_a"),
  seed("tomato", 4, 2), crop("tomato", 9, "tomato"),
  seed("cauliflower", 5, 2), crop("cauliflower", 12, "cauliflower"),
  seed("sunflower", 6, 3), crop("sunflower", 15, "sunflower"),
  seed("pumpkin", 8, 3), crop("pumpkin", 20, "pumpkin"),
] });
