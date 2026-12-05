# Skerra

The engine's realistic 3D world: an island two kilometres across in a
northern sea, walked in first person. It is the showcase's open-world
acceptance scene and covers:

- **Terrain and streaming:** a generated, eroded island (`content/terrain/island.ts`).
  The cook builds a macro level, then 4 x 4 detail tiles that stream as one terrain.
  Nine PBR layers, from six scanned materials (eleven maps), are painted by height, slope,
  convexity, talus and water. On arrival the camera dives from the sky to the
  walker as the finer tiles stream in.
- **Water:** the sea round the island over the terrain as its seabed, and its
  generated rivers and lakes. The walker wades, floats and swims.
- **Vegetation:** spruce, pine and birch woods, boulders, mossy stones, ferns,
  flowers and grass: eight covers scattered by layer, shade and moisture.
  The grass parts round the walker.
- **Vehicle:** a car parked on the meadow above the start bay, on a track
  graded into the terrain: a raycast og.Vehicle with a chase camera, tyre
  smoke, skid marks, an engine hum and a speed readout.
- **Sky:** day and night (a day in 24 minutes), layered clouds and the
  weather's round (fair, cloudy, rain, storm, drizzle, fog, clear), with fog and haze.
- **Rendering:** sun shadows, AO, bloom, AgX tone mapping, TAA and auto
  exposure, under the low, medium and high quality presets.

## Controls

WASD to move, the mouse to look, Shift to run, Space to jump (and to swim
up). T passes an hour and a half, R moves the weather on, G steps the graphics quality.
E gets in or out of the car; in it, W and S drive and brake, A and D steer,
Space is the handbrake.

## Review

`project.ts` `screens` lists the reviewed frames. Each one is a `spot:<name>`
command (`src/views.ts`) that sets the place, the hour and the weather at time
zero, followed by a screenshot six seconds later. `tests/` holds the
playtests: walking, swimming, the clock, the weather, the quality presets,
determinism, the tiled terrain from the air (`spot:overview`, `oblique`,
`ridge`), the arrival's dive, the car, and the frame budget on an L4 at 1280x720.

Assets are listed in `LICENSES.md` and pinned in `og-assets.json`.
