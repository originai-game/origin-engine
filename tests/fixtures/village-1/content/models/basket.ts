import { file } from "@origingame/engine/author";
import { items } from "../../lib/house-model.ts";
import { basket } from "../../lib/props.ts";

// The farmer's pack basket.
export default file.model({ kind: "geometry", desc: { items: items(basket()) } });
