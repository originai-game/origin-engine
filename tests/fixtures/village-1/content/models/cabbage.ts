import { file } from "@origingame/engine/author";
import { items } from "../../lib/house-model.ts";
import { cabbage } from "../../lib/props.ts";

// One cabbage of a bed.
export default file.model({ kind: "geometry", desc: { items: items(cabbage()) } });
