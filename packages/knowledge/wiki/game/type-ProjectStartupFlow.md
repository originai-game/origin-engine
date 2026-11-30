<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ProjectStartupFlow"></a>

### `ProjectStartupFlow` (struct)

The dialogue started before GameDesc.start; no source code or pack metadata.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `dialogue` | `string` | `""` | — | — | — | The dialogue's physical cooked ID, resolved by og inspect project from its checked project ref. |
| `screen` | `ProjectFlowScreen` | `"engine"` | — | — | optional | Who draws the flow; omitted means engine. |
| `fit` | `BackgroundFit` | `"cover"` | — | — | optional | How the flow's video plate fits the viewport (`cover` default, or `contain`). |

```rust
/// The dialogue started before GameDesc.start; no source code or pack metadata.
#[og::strict]
pub struct ProjectStartupFlow {
    /// The dialogue's physical cooked ID, resolved by og inspect project from its checked project ref.
    pub dialogue: String,
    /// Who draws the flow; omitted means engine.
    #[og::optional]
    pub screen: ProjectFlowScreen,
    /// How the flow's video plate fits the viewport (`cover` default, or `contain`).
    #[og::optional]
    pub fit: BackgroundFit,
}
```

<sub>Module `game` line 427</sub>
