// src/scene.ts with 4x MSAA (each sample's own nodes and opaque depth in
// the resolve):
//
//   og run tests/fixtures/oit-layers/src/msaa.ts --size 1600x900 --commands "1:screenshot;2:screenshot;3:screenshot;3.7:screenshot;4.1:screenshot;4.15:quit"
import { og } from "@origingame/engine";
import { scene } from "./scene.ts";

export default og.game(scene("msaa4"));
