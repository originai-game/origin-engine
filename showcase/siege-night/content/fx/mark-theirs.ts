import { file } from "@origingame/engine/author";
import { cracking, looming } from "../../lib/mark.ts";

// Where a mangonel's stone will come down: get off it.
const SECONDS = 2.2;
export default file.vfx({ duration: SECONDS, elements: [...cracking(3.4, SECONDS, 3).elements, ...looming(3.4, SECONDS).elements] });
