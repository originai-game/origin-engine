// src/scene.ts with 4x MSAA (each sample's own nodes and opaque depth in
// the resolve):
//
//   og run tests/fixtures/oit-layers/src/msaa.ts --size 1600x900 --commands "wait:1;screenshot;wait:1;screenshot;wait:1;screenshot;wait:0.7;screenshot;wait:0.4;screenshot;wait:0.05;quit"
import { og } from "@origingame/engine";
import { scene } from "./scene.ts";

export default og.game(scene("msaa4"));
