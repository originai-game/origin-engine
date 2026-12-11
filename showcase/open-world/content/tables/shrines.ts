import { file, ref } from "@origingame/engine/author";

const relic = (row: string) => ({ table: ref("base/tables/relics"), row });

export default file.table({
  record: "Wayshrine",
  rows: [
    { id: "hearth", values: { name: { text: { key: "shrine.hearth", base: "Hearthstone Cairn" } }, x: 0, z: -50, relic: relic("ember"), cacheX: 0, cacheZ: -44, streamed: false, flame: [1, 0.62, 0.25] } },
    { id: "windward", values: { name: { text: { key: "shrine.windward", base: "Windward Ridge" } }, x: 34, z: -62, relic: relic("feather"), cacheX: 28, cacheZ: -54, streamed: true, flame: [0.6, 0.75, 1] } },
    { id: "tidewatch", values: { name: { text: { key: "shrine.tidewatch", base: "Tidewatch Tor" } }, x: -28, z: -58, relic: relic("tideglass"), cacheX: -28, cacheZ: -51, streamed: true, flame: [0.25, 1, 0.85] } },
  ],
});
