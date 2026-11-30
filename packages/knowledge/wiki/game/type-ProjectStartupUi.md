<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ProjectStartupUi"></a>

### `ProjectStartupUi` (struct)

og-project.json's `ui`: the UI's pack and seed colours, independent of the look, given to og.ui.configure before GameDesc.start (the game's own og.ui.configure calls merge over them).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pack` | `string` | `""` | — | — | optional | The pack's physical cooked ID (`@themes/<slug>`, `@styles/<slug>` or a project pack's), resolved by og project; omitted means the default pack. |
| `seeds` | `Readonly<Record<string, string>>` | `{}` | — | — | optional | The UI's seed colours by seed name (UiSeeds' fields), each sRGB `#rrggbb`, over the pack's own. |

```rust
/// og-project.json's `ui`: the UI's pack and seed colours, independent of the look, given to og.ui.configure before GameDesc.start (the game's own og.ui.configure calls merge over them).
#[og::strict]
pub struct ProjectStartupUi {
    /// The pack's physical cooked ID (`@themes/<slug>`, `@styles/<slug>` or a project pack's), resolved by og project; omitted means the default pack.
    #[og::optional]
    pub pack: String,
    /// The UI's seed colours by seed name (UiSeeds' fields), each sRGB `#rrggbb`, over the pack's own.
    #[og::optional]
    pub seeds: Map<String>,
}
```

<sub>Module `game` line 440</sub>
