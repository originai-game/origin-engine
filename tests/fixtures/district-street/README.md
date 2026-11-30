# District street

A 240 × 160 m cook-time district laid on a generated hillside (up to
36 m of relief): its streets are corridors of the terrain, each line
following the ground smoothed over 30 m and conformed into it by the
roads' grader, banked into the hills at 2:1 in cut and 1.5:1 in fill,
painted with the terrain's stone layer out to the shoulders; its lots are
levelled as plots are and block backs no lot takes stay the hillside's
turf. The
terrain's materials stage lays turf on the flats, rock on the steep faces
and earth on the crests. Seeded building heights, facade materials,
residential entrances and shopfronts. The street-facing ground storey has
recessed doors, framed shop windows and a projecting stone base course;
rear and party walls use the separate windowed rule. These are authored
fixture rules, not an engine town or style preset.

Readers: og-cook's district integration test checks that the entrances,
shop glazing and plinth survive merging and every generated LOD. The L4
look capture drives this project's camera: street until tick 180, then a
block overview. Capture both at 1920×1080 and 390×844; a two-second street
walk fits before the camera switches.

Textures are pinned by `og-assets.json`; install with the repository's
asset tool. The source image is generated at authoring time, and the
normal, roughness/metalness and occlusion maps come from `og materials
make`. No image generation or building generation runs in the game.

The camera follows the ground and reports street/block coverage and an
above-road invariant
through `og.assert`. Its explicit 512 MiB streaming allowance admits the
whole look-capture area; this is not the texture-memory budget test.
Capture timing separately from screenshots and walk-frame readbacks.
Captures and measurements live outside Git.
