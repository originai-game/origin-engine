import { file, ref } from "@origingame/engine/author";

// What grows and lies under the trees: the rocks, ferns and flowers. A scene
// of its own so the island's start (content/scenes/island.ts) does not wait
// for it: src/main.ts asks for its group once play has started, and the
// cover fades in as it arrives.
const UNDERGROWTH = [
  "plants/fern-scan", "plants/daisy", "rocks/namaqualand-boulder-02", "rocks/rock-moss-set-02",
].map((m) => ref(`base/models/${m}`));

export default file.scene({
  name: "Undergrowth",
  entities: [],
  streams: { undergrowth: { assets: UNDERGROWTH, priority: 5 } },
});
