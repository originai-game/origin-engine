import { file } from "@origingame/engine/author";
import { items } from "../../lib/house-model.ts";
import { washing } from "../../lib/props.ts";

// Washing hung out in a yard.
export default file.model({ kind: "geometry", desc: { items: items(washing()) } });
