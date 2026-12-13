// src/scene.ts in the weighted mode, for comparison:
//
//   og run tests/fixtures/oit-layers/src/weighted.ts --size 1600x900 --commands "1:screenshot;2:screenshot;3:screenshot;3.7:screenshot;4.1:screenshot;4.15:quit"
import { og } from "@origingame/engine";
import { scene } from "./scene.ts";

export default og.game(scene("off", "weighted"));
