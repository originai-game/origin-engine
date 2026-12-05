# Theme dimensions

A UI recipe (`file.theme`) picks one value per token dimension; each value
is one JSON file here, `<dimension>/<value>.json`, and the recipe compiler
turns the picks into a pack layer. Every file has an `about` line, which `og
api list --kind dimension` prints beside the value; what each dimension
decides is `og-cook`'s `ui_themes::DIMENSIONS`. The engine ships no recipe: a
game writes its own. og-cook's `the_theme_dimensions_name_real_things` test
checks every value: the files it names exist and are pinned, fonts carry the
family names the files give, and keys and classes are ones the default pack
declares.

| Dimension | Keys | Compiles into |
|---|---|---|
| `shape` (round, soft, sharp, cut, cut4, pixel, brush) | `radius` (the eight radius tokens), `corner`, `panelCorner`, optional `steppedCapsule` | `theme.radius` and `Surface.*` corner SDFs |
| `surface` (glass, lipped, wood, brushed, ink, neon, pixel) | `variants` (`Surface.*` / `Type.*` grammar dressing), optional `theme` (`shadow` depth tokens) | `variants`, `theme` |
| `type` | `fonts` (files), `families` (each role's family, as the file names it), `cjk` (the CJK fallback family), `fontFamily` (the pack's four lists), `tracking` (fixes per step, merged over the default's) | `fonts`, `theme.fontFamily`, `theme.tracking` |
| `motion` | `variants` (every motion slot's classes), `theme` (the HUD's `duration`, `scale`, `opacity` and `stroke` steps) | `variants`, `theme` |
| `layout` (rail, centered, arcade, compact) | `variants` (`Screen.*` and `Hud.*` layout slots), `layout` (default HUD band, screen arrangements and breakpoint overrides) | `variants`, `layout` |
| `effects` | `textures` (particle textures), `textGlow`, `shadow` (`glow`, `drop`, `soft`, `none`), optional `ink` and `pixel` (hard stepped shadows) | the effect presets' textures, glow and shadow tokens |
| `icons` | `set` (the icon set), `colors` (the `icon-*` tokens; a bare name is a colour role) | `iconSet`, `theme.colors` |
| `sound` | `sounds` (per event: `clips`, `volume`, `pitch`), in pack format | `sounds` |
| `density` | `density` (`compact`, `comfortable` or `touch`) | `density`, emitted onto the UI root as `density-<name>` |

The palette is the recipe's own `color` (its seeds, `variant`, `tone` and
`neutralChroma`), not a dimension. The type values carry the display
`fontSize` steps in `theme`. `shape` propagates its corner SDF onto
`Surface.*` slots automatically, `surface` layers material/depth treatment
without clobbering `shape` corners, and `pack.variants` refines any slot last.

The sound sets' clips are in `templates/styles/shared/sfx/<set>/`, mastered
by `templates/tools/master-theme-sounds.ts` (prompts, sources and levels).
