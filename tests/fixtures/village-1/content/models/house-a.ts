import { file } from "@origingame/engine/author";
import { house } from "../../lib/house.ts";
import { items } from "../../lib/house-model.ts";
import { HOUSES } from "../../lib/houses.ts";

// One of the village's kinds of house: its numbers are in lib/houses.ts, how it is built in lib/house.ts.
export default file.model({ kind: "geometry", desc: { options: { collider: true }, items: items(house(HOUSES["house-a"]!).made) } });
