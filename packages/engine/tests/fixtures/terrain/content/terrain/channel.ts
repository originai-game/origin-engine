import { file } from "@origingame/engine/author";
import { channel, columns, rows, heights } from "../../lib/basin.ts";

export default file.terrain({
  source: {kind: "heightfield", field: {columns, rows, heights}},
  generate: channel,
  tile: 32,
});
