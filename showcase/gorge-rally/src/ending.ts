// Once the run is over and the truck has rolled to a stop, the results.
import { defineSystem } from "@origingame/engine";
import { must } from "./must.ts";
import { Rally } from "./rally.ts";
import { screens, showScreen } from "./ui.tsx";

const ROLL_OUT = 2.2;

export const Ending = defineSystem("Ending", { reads: [Rally], writes: [screens.Request], after: ["Timing"], state: "session", value: "playing" }, (_q, _t, world) => {
  const r = must(world.resource(Rally));
  if (r.phase >= 2 && r.ended > ROLL_OUT && screens.top(world) === "playing") showScreen(world, "result");
});
