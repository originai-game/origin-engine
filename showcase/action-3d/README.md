# Ashfall Keep

Showcase: a third-person action slice. A knight fights three revenants in a
keep's courtyard at dusk, with braziers, ground fog and breakable props. It
covers skeletal animation and blending, foot-lock IK, the character
controller, physics and ragdolls, hit stop, shake and impact effects, AI on a
navmesh, the orbit camera, and audio events. It is an og game in TypeScript
through the public API, and runs on the native and web hosts.

```sh
og run .                                     # play it
og run . --commands "0:shell_show:playing;0:duel"   # the knight fights on his own
og test .                                    # its playtests
```

## Controls

| Key / mouse | Pad | What |
|---|---|---|
| WASD | left stick | Move (Shift walks) |
| Mouse | right stick | Camera |
| Left button, J | X | Attack: slash, backslash, charged slash |
| Right button, K | Y | Heavy attack (charged slash) |
| Space, L | A | Roll, with invulnerable frames |

## Layout

| Path | What |
|---|---|
| `src/courtyard.ts` | The courtyard: stone, gate, braziers, lights, props, fog, wind |
| `src/knight.ts` | The knight: controller, combo, roll, camera, the `duel` autopilot |
| `src/revenants.ts` | The revenants: perception, behaviour, navigation, blows, death, ragdolls |
| `src/impact.ts` | What a blow does: hit stop, shake, effects, sounds, props knocked about |
| `content/scenes/keep.ts` | The start scene; its streaming group holds the courtyard's art |
| `tests/action.og.ts` | Gameplay facts, replay hash and the frame budget |

The boot holds the engine, the shell and the characters' skeletons and clips.
The courtyard's group streams behind the title, and the loading screen waits
on it.

## Assets

Pinned in `og-assets.json` (`bun scripts/assets.ts ensure`), not in Git.

| Files | Source | Licence |
|---|---|---|
| `assets/characters/*.glb` | Concept art generated through the Origin platform, then modelled, textured and rigged from it with Meshy image-to-3D through the Origin platform; skinned to the original characters' skeleton and clips, split into armour, cloth and skin materials (the revenant's alpha-cut rags), reduced to 24k triangles and their maps to the download budget (the knight's base colour 2K) for this scene | Origin platform terms |
| `assets/props/{sword,axe,brazier,column}.glb` | Generated with Meshy through the Origin platform | Origin platform terms |
| `assets/props/{barrel,crate,lantern}/`, `assets/textures/` | [Poly Haven](https://polyhaven.com) (`barrel_03`, `wooden_crate_01`, `Lantern_01`, monastery_stone_floor and stone-brick) | CC0 |
| `assets/audio/*.mp3` | Generated through the Origin platform | Origin platform terms |
| `assets/vfx/cinematic-realism/` | Origin Engine's cinematic-realism effect pack (`og add vfx`) | MIT |
| `assets/fonts/` | Noto Sans, Noto Sans SC | SIL OFL 1.1 |
