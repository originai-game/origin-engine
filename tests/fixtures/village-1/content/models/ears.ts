import { file } from "@origingame/engine/author";
import { items } from "../../lib/house-model.ts";
import { ears } from "../../lib/props.ts";

// The ripe ears standing over the rice.
export default file.model({ kind: "geometry", desc: { items: items(ears()) } });
