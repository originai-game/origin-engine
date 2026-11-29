# shooter: built-in components

The loadout and the combat HUD (the squad, objectives, radar, round and
score, pickups, damage dealt, the interaction prompt, the effects, the
vitals and the ability bar). They draw what the game tells them and report
intents with stable ids. They never compute damage, spread, reloads, kills
or legality. Team and match scores belong to `arena`. `Crosshair`,
`AmmoCounter`, `DamageDirection` and `Killfeed` are in `../hud/`, since
any game with aiming uses them. Pack slots own visual treatment.

A game imports one by name from `@origingame/engine/ui/components`, with
its props as typed in its `.tsx` (`<Name>Props`, each prop documented
there); `fixtures` in the same file are its cases. How components are built
and dressed is `../README.md`.

## Members

| Component | File | What it is |
| --- | --- | --- |
| `ShooterAbilities` | `shooter/abilities` | The ability bar at the foot of the screen. |
| `CombatHud` | `shooter/combat-hud` | The shooter's whole HUD. |
| `ShooterDamage` | `shooter/damage` | Damage the player deals, beside the reticle. |
| `ShooterEffects` | `shooter/effects` | The effects on the player, over the vitals. |
| `Loadout` | `shooter/loadout` | A loadout screen over the scene. |
| `ShooterObjectives` | `shooter/objectives` | The objectives at the screen's top corner. |
| `ShooterPickups` | `shooter/pickups` | The pickup feed lower on the screen's side. |
| `ShooterPrompt` | `shooter/prompt` | What the player can do with what is in front of them, under the aim. |
| `ShooterRadar` | `shooter/radar` | The radar at the screen's top corner. |
| `ShooterRound` | `shooter/round` | The round on a plate lit along its top, its time left beside it, and the score with the player's side in its blue against the other's red. |
| `ShooterSquad` | `shooter/squad` | The squad at the screen's top corner. |
| `ShooterVitals` | `shooter/vitals` | The player's vitals at the screen's bottom corner. |

## Gallery

`bun packages/engine/src/node/gallery.ts --only shooter/` draws every member's fixtures under every pack.
