import { file } from "@origingame/engine/author";
import { items } from "../../lib/house-model.ts";
import { silvergrass } from "../../lib/props.ts";

// Silvergrass by the stream, gone to straw.
export default file.model({ kind: "geometry", desc: { items: items(silvergrass()) } });
