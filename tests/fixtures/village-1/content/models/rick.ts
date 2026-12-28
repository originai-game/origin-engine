import { file } from "@origingame/engine/author";
import { items } from "../../lib/house-model.ts";
import { rick } from "../../lib/props.ts";

// A straw rick on a harvested terrace.
export default file.model({ kind: "geometry", desc: { items: items(rick()) } });
