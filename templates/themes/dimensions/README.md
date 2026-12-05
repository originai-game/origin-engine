# Theme dimensions

A UI recipe (`file.theme`) picks one value per dimension; each value is one
JSON file here, `<dimension>/<value>.json`, and the recipe compiler turns
the picks into a pack layer. Every file has an `about` line, which `og api
list --kind dimension` prints beside the value; what each dimension decides
is `og-cook`'s `ui_themes::DIMENSIONS`. The recipes beside this directory
(`../<name>/theme.ts`) are examples a game copies with `og add style <name>
--from <recipe>`. og-cook's
`the_theme_dimensions_name_real_things_and_draw` test checks every value:
the files it names exist and are pinned, fonts carry the family names the
files give, keys are ones the default pack declares, and the art draws.

| Dimension | Keys | Compiles into |
|---|---|---|
| `material` (glass, metal, paper, plastic, flat, matte, wood, cloth, stone, pixel, ink) | `panel` (optional: a header band, `{"header": {height, color, rule, lift}}`), `art` (the generator's material layers, `templates/tools/theme-art.ts`), `tone` (`dark` or `light`: the tone of the one palette it is drawn for), `faces` (per surface: OKLCH lightness `[top, bottom]`, chroma, and hue `n` neutral or `a` accent), `primary` (the primary button's lightness band), `text` (the lightness band a face under text keeps) | the art spec's `material`; the faces' palette |
| `shape` | `art` (the generator's shape: `family`, `radius`, `cut`, `step`, `wobble`), `radius` (the eight radius tokens) | the art spec's `shape`; `theme.radius` |
| `type` | `fonts` (files), `families` (each role's family, as the file names it), `cjk` (the CJK fallback family), `fontFamily` (the pack's four lists), `tracking` (fixes per step, merged over the default's) | `fonts`, `theme.fontFamily`, `theme.tracking` |
| `motion` | `variants` (every motion slot's classes), `theme` (the HUD's `duration`, `scale`, `opacity` and `stroke` steps), `params` (`switch-motion`, the switch's transition a frame takes) | `variants`, `theme` |
| `frame` (lipped, flat, line, edge, gilt) | `about` alone; the Surface Recipe compiler writes the slots: the controls' slots on the pack's drawn parts: panels, buttons, tabs, ranges, checks, bars, tooltips, toasts, rows, the prompt | `variants` |
| `selection` (sticker, ribbon, cursor, underline, bar) | `about` alone; the Surface Recipe compiler writes the slots: the menu's current entry and a selected row | `variants` |
| `pattern` (stripes, sunburst, speed-lines, scanlines, grid, grain) | `about` alone; the Surface Recipe compiler writes the slots: the screen's backdrop, glow and texture | `variants` |
| `heading` (drop, outline, glow, slant, engraved) | `about` alone; the Surface Recipe compiler writes the slots: the screen heading, the title wordmark and the note | `variants` |
| `layout` (rail, centered, arcade, compact) | `variants` (`Screen.*` and `Hud.*` layout slots), `layout` (default HUD band, screen arrangements and breakpoint overrides) | `variants`, `layout` |
| `ornament` | `art` (one ornament: `kind`, `size`, `alpha`, `inset`); a recipe names one per slot | the art spec's `ornament`; `brackets` and `filigree`/`runes` on `panel`, `plate` or `slot` also put the GPU marks `surface-brackets` / `surface-filigree` on those surfaces |
| `effects` | `textures` (particle textures), `textGlow`, `shadow` (`glow`, `drop`, `soft`, `none`), optional `ink` and `pixel` | the effect presets' textures, glow and shadow tokens |
| `icons` | `set` (the icon set), `colors` (the `icon-*` tokens; a bare name is a colour role) | `iconSet`, `theme.colors` |
| `sound` | `sounds` (per event: `clips`, `volume`, `pitch`), in pack format | `sounds` |
| `density` | `density` (`compact`, `comfortable` or `touch`) | `density`, emitted onto the UI root as `density-<name>` |

The four surface dimensions (`frame`, `selection`, `pattern`, `heading`)
hold their `about` line alone: og-ui-next's typed Surface Recipe compiler
(`crates/og-ui-next/src/theme/compile/`) writes their slot classes from the
value's name. The type values carry the display `fontSize` steps in `theme`.
A pack is then its colours, one pick per dimension and only the overrides no
value has.

Colour refs inside `art` are palette roles, `top` and `bottom` (the piece's
face), hex, or `{"mix": [a, b, t]}`; a material's grain and rim tones mix
from its own face and the outline, so a material needs no extra roles.

The sound sets' clips are in `templates/styles/shared/sfx/<set>/`, mastered
by `templates/tools/master-theme-sounds.ts` (prompts, sources and levels).
