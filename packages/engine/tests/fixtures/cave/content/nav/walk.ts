import { file, ref } from "@origingame/engine/author";

export default file.navmesh({ terrains: [{ terrain: ref("base/terrain/hill") }], bounds: { min: [-78, -40, -78], max: [78, 50, 78] } });
