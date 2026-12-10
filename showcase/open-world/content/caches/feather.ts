import { file } from "@origingame/engine/author";
import { relicPickup } from "../../lib/caches.ts";

export default file.scene({ name: "feather cache", entities: [relicPickup("relic-feather", "feather", 1, 0, 0), relicPickup("shard-feather", "shard", 2, 1.6, -1.2)] });
