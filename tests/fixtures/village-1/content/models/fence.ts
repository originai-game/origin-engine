import { file } from "@origingame/engine/author";
import { items } from "../../lib/house-model.ts";
import { fence } from "../../lib/props.ts";

// Two metres of bamboo fence.
export default file.model({ kind: "geometry", desc: { items: items(fence()) } });
