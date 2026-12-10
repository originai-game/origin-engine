import { file } from "@origingame/engine/author";
import { relicPickup } from "../../lib/caches.ts";

export default file.scene({ name: "ember cache", entities: [relicPickup("relic-ember", "ember", 1, 0, 0), relicPickup("shard-ember", "shard", 20, 0.9, -1.2), relicPickup("hoard-ember", "shard", 10, -0.9, -1.6)] });
