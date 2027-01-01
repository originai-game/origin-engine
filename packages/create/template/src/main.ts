import { og } from "@origingame/engine";
import "./locales.ts";

export default og.game({
  // Who `og play "go:<where>"` moves, and with which action: name the player so. A car is { entity, steer, throttle, brake }.
  go: { entity: "hero", move: "move" },
  start(world) {
    // Build the game's world here: the game opens in it.
    // What the player does is an action, with its keys and the `label` a player reads:
    // og.input.defineAction(world, { name: "jump", label: "Jump", bindings: [{ control: "Space" }, { control: "pad.a" }] });
  },
  // The loading screen (mountLoading), the HUD and the menus go up with `ui: mountUi`. They start here: og brief uiScreen "<the idea of this game's interface>: <each element and its words>"
});
