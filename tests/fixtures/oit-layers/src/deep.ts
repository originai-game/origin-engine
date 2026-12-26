// src/scene.ts with 32 layers a pixel: the fires and smoke sorted exactly
// where the 4 of src/main.ts resolve them weighted:
//
//   og run tests/fixtures/oit-layers/src/deep.ts --size 1600x900 --commands "wait:1;screenshot;wait:1;screenshot;wait:1;screenshot;wait:0.7;screenshot;wait:0.4;screenshot;wait:0.05;quit"
import { og } from "@origingame/engine";
import { scene } from "./scene.ts";

export default og.game(scene("off", "linkedList", 32));
