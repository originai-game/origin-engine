import { og } from "@origingame/engine";
import "./locales.ts";

export default og.game({
  // Who `og play "go:<where>"` moves, and with which action: name the player so. A car is { entity, steer, throttle, brake }.
  go: { entity: "hero", move: "move" },
  start(world) {
    // Build the game's world here: the game opens in it.
  },
  // The HUD and the menus go up with `ui: mountUi`. They start here: og brief uiScreen "<the idea of this game's interface>: <each element and its words>"
});
