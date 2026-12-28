import { file } from "@origingame/engine/author";
import { items } from "../../lib/house-model.ts";
import { hat } from "../../lib/props.ts";

// The farmer's straw hat.
export default file.model({ kind: "geometry", desc: { items: items(hat()) } });
