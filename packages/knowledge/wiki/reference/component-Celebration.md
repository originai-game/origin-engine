<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Celebration"></a>
### `Celebration`

A reward over the HUD, replayed for each new shot id. The level badge is an opaque foreground above every ray and particle: anticipation, impact, then a still number under settling light. Celebrate's slots own its frame, keyframe timing, backlight material and all four emitter resources. Packs replace the treatment, not just its tint. Reduced motion keeps the badge readable without particles or scale movement.

`import { Celebration } from "@origingame/engine/ui/components"` (kit `hud`, `packages/engine/src/ui/components/hud/celebration.tsx`).

| Prop | Type | What |
|---|---|---|
| `kind` | `string` | confetti falls from the top; burst throws a central flash and sparks; levelUp frames the new level over staged light; fireworks overlap shells inside the surface. |
| `shots?` | `ReadonlyArray<{ id: string }>` | Its plays, each { id } (the tick it fired, as text): a new id plays it again; a kept one plays once. |
| `title?` | `string` | levelUp: the big word; empty is Level up. |
| `value?` | `string` | levelUp: the new level (12); empty is none. |

Pack slots: `Celebrate.backlight`, `Celebrate.badge`, `Celebrate.confetti`, `Celebrate.crest`, `Celebrate.embers`, `Celebrate.firework`, `Celebrate.flash`, `Celebrate.heading`, `Celebrate.impact`, `Celebrate.light`, `Celebrate.scrim`, `Celebrate.shockwave`, `Celebrate.sparks`, `Celebrate.stage`, `Celebrate.title`, `Celebrate.value`.

Fixtures: `default`, `confetti`, `burst`, `fireworks`.
