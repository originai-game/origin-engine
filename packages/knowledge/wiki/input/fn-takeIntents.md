<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-takeIntents"></a>

### `og.input.takeIntents`

Drain accepted intents in delivery order for recording. Call regularly; no presentation state is included.

```ts
og.input.takeIntents(world: World): readonly RecordedIntent[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The game world. |

**Returns** `readonly RecordedIntent[]`.

Binding symbol `og_input_take_intents` · publish builds: kept

```rust
/// Drain accepted intents in delivery order for recording. Call regularly; no presentation state is included.
pub fn takeIntents(
    /// The game world.
    world: World,
) -> List<RecordedIntent> {
}
```

<sub>Module `input` line 35</sub>
