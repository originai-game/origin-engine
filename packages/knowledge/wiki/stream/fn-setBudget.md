<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="fn-setBudget"></a>

### `og.stream.setBudget`

Set the memory budget from the next tick boundary; a lower one evicts the lowest-priority groups until the rest fit.

```ts
og.stream.setBudget(world: World, bytes: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `bytes` | `number` | no | The bytes resident groups may take. |

**Returns** `Result<void>`: Refused for a negative or non-finite size.

Binding symbol `og_stream_set_budget` · publish builds: kept

```rust
/// Set the memory budget from the next tick boundary; a lower one evicts the lowest-priority groups until the rest fit.
#[og::returns("Refused for a negative or non-finite size.")]
pub fn setBudget(
    /// The world.
    world: World,
    /// The bytes resident groups may take.
    bytes: f64,
) -> Result<Void> {
}
```

<sub>Module `stream` line 202</sub>
