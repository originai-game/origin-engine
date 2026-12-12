// The view. Behind the title it glides along a rail over the cavern
// (og.CameraRail following a dolly on a looping tween); in play og.Follow2D
// keeps the first runner in view within the level's bounds, and the
// guardian's arena holds it in a room of its own (og.CameraZone). A dash
// kicks it, a blow shakes or punches it (src/runner.ts, src/foes.ts);
// og.systems.viewportFit keeps a 4:3 play area on narrow screens.
import { og, defineResource, defineSystem, u32, type World } from "@origingame/engine";
import { orthographic, viewHeight } from "./art.ts";
import { runnerOf } from "./runner.ts";
import { LEVEL_WIDTH, PLACE, must } from "./state.ts";

/** Which way the camera works: 0 the title's rail, 1 following the runner. */
export const View = defineResource("CavernView", { following: u32() });

const ASPECT = 16 / 9;

export function startCamera(world: World): void {
  const low = viewHeight(world) / 2;
  Object.assign(must(world.resource(og.Camera)), {
    orthographic: orthographic(world),
    height: viewHeight(world),
    position: { x: (viewHeight(world) * ASPECT) / 2, y: low + 1, z: 50 },
    // Match the HUD's ink where integer scaling leaves a margin.
    background: { r: 0.007, g: 0.004, b: 0.016 },
  });
  // The title's dolly: it drifts along the meadow and back, the rail carrying the view with it.
  const dolly = must(world.spawn({ name: "dolly", position: { x: 10, y: low + 1, z: 0 } }));
  must(world.insert(dolly, og.CameraRail, { points: 3, p0: { x: 10, y: low + 1, z: 50 }, p1: { x: 40, y: low + 2.5, z: 50 }, p2: { x: 70, y: low + 1.5, z: 50 }, smoothTime: 0.6 }));
  must(og.tween.to(world, { entity: dolly, field: "position.x", to: 70, duration: 24, ease: "power1.inOut", yoyo: true, repeat: -1 }));
  // The arena: a room the view keeps to while the runner is in it.
  const arena = must(world.spawn({ name: "arena-view" }));
  const half = (viewHeight(world) * ASPECT) / 2;
  must(world.insert(arena, og.CameraZone, { min: { x: PLACE.arena - 1, y: 0 }, max: { x: PLACE.arena - 1 + Math.max(2 * half, PLACE.wall + 9 - PLACE.arena), y: 2 * low + 1.5 }, priority: 1, scrollTime: 0.6 }));
}

/** On play the view leaves the rail and follows the first runner; back on the title it returns to the rail. */
export const CameraDirector = defineSystem(
  "CameraDirector",
  { writes: [View, og.Follow2D, og.CameraRail], reads: [og.Transform, og.ArtPixels] },
  (_q, _t, world) => {
    const view = must(world.resource(View));
    const playing = world.state("session") !== "title";
    const hero = runnerOf(world, 0);
    if (playing && view.following === 0 && hero !== null) {
      const low = viewHeight(world) / 2;
      const half = (viewHeight(world) * ASPECT) / 2;
      must(world.insert(hero, og.Follow2D, {
        offset: { x: 0, y: 2.8 }, deadZone: { x: 0.5, y: 1.4 }, smoothTime: 0.2, smoothTimeY: 0.4, lookAhead: 0.3, lookAheadMax: { x: 3.5, y: 0 },
        clamp: true, boundsMin: { x: half, y: low }, boundsMax: { x: LEVEL_WIDTH + 20 - half, y: low + 1.5 },
      }));
      const dolly = world.find("dolly");
      if (dolly !== null) must(world.remove(dolly, og.CameraRail));
      view.following = 1;
      og.assert.reachable("the view follows the runner");
    }
  },
);

export function cameraFacts(world: World) {
  const cam = must(world.resource(og.Camera));
  return { camX: Number(cam.position.x.toFixed(2)), camY: Number(cam.position.y.toFixed(2)), following: must(world.resource(View)).following };
}
