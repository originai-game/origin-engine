import { file } from "@origingame/engine/author";
import { relicPickup } from "../../lib/caches.ts";

export default file.scene({ name: "tideglass cache", entities: [relicPickup("relic-tideglass", "tideglass", 1, 0, 0), relicPickup("shard-tideglass", "shard", 2, 1.6, -1.2)] });
