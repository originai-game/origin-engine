<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`system`](../system.md) · [index](../index.md)

<a id="type-StateDesc"></a>

### `StateDesc` (struct)

A state machine (GameDesc.states): a name and the values it moves between; it holds one at a time, and world.setState moves it as the next tick begins. Its value is world state: saves, the hash and replays carry it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its unique name. |
| `values` | `readonly string[]` | `[]` | — | — | — | Its values, at least one, each unique. |
| `initial` | `string` | `""` | — | — | optional | The value it starts in; empty or omitted: the first. |

```rust
/// A state machine (GameDesc.states): a name and the values it moves between; it holds one at a time, and world.setState moves it as the next tick begins. Its value is world state: saves, the hash and replays carry it.
pub struct StateDesc {
    /// Its unique name.
    pub name: String,
    /// Its values, at least one, each unique.
    pub values: List<String>,
    /// The value it starts in; empty or omitted: the first.
    #[og::optional]
    pub initial: String,
}
```

<sub>Module `system` line 15</sub>
