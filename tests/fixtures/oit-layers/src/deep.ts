// src/scene.ts with 32 layers a pixel: the fires and smoke sorted exactly
// where the 4 of src/main.ts resolve them weighted:
//
//   og run tests/fixtures/oit-layers/src/deep.ts --size 1600x900 --commands "1:screenshot;2:screenshot;3:screenshot;3.7:screenshot;4.1:screenshot;4.15:quit"
import { og } from "@origingame/engine";
import { scene } from "./scene.ts";

export default og.game(scene("off", "linkedList", 32));
