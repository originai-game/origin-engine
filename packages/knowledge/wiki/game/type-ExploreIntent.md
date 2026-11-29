<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ExploreIntent"></a>

### `ExploreIntent` (desc struct)

An intent `og explore` sends (ExploreDesc.intents).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `event` | `string` | `""` | — | — | — | The event's name. |
| `values` | `readonly WireValue[]` | `[]` | — | — | — | The payloads to send, as objects of its fields. Empty: drawn from its reflection (each enum variant, a ranged integer's values, both bools, a ranged float's min, middle and max; other fields at their defaults). |

```rust
/// An intent `og explore` sends (ExploreDesc.intents).
#[og::desc]
pub struct ExploreIntent {
    /// The event's name.
    pub event: String,
    /// The payloads to send, as objects of its fields. Empty: drawn from its reflection (each enum variant, a ranged integer's values, both bools, a ranged float's min, middle and max; other fields at their defaults).
    pub values: List<WireValue>,
}
```

<sub>Module `game` line 576</sub>
