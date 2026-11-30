import { og, math, defineResource, defineSystem, f64 } from "@origingame/engine";

// Keep the individual f64 results, not their sum: a one-ULP difference in
// one function must not disappear when added to a much larger result.
const Results = defineResource("MathResults", {
  sin: f64(), cos: f64(), tan: f64(), asin: f64(), acos: f64(),
  atan: f64(), atan2: f64(), exp: f64(), log: f64(), pow: f64(), offset: f64(),
});
const Calculate = defineSystem("Calculate", { writes: [Results] }, (_q, time, world) => {
  const result = world.resource(Results);
  if (!result.ok) throw new Error(result.reason);
  const r = result.value;
  if (og.input.isActionJustPressed(world, "shift") || og.input.isActionJustPressed(world, "playingShift")) r.offset += 0.1;
  const x = time.tick / 13 + r.offset;
  const unit = (time.tick % 19 - 9) / 10;
  r.sin = math.sin(x); r.cos = math.cos(x); r.tan = math.tan(x);
  r.asin = math.asin(unit); r.acos = math.acos(unit); r.atan = math.atan(x);
  r.atan2 = math.atan2(unit, x - 2); r.exp = math.exp(x); r.log = math.log(x + 0.1);
  r.pow = math.pow(x + 0.1, 1.7);
});
export default og.game({
  tick: 60, seed: 42, resources: [Results], systems: [Calculate],
  start(world) {
    const action = og.input.defineAction(world, { name: "shift", bindings: [{ control: "KeyX" }] });
    if (!action.ok) throw new Error(action.reason);
  },
  commands: {
    // A route's initialization must precede its time-zero input, just as
    // GameDesc.start must precede the first event on either host.
    enter_playing(world, args) {
      const action = og.input.defineAction(world, { name: "playingShift", bindings: [{ control: args[0] ?? "KeyY" }] });
      if (!action.ok) throw new Error(action.reason);
    },
  },
});
