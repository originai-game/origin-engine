<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-completions"></a>

### `og.load.completions`

The world's journal of host-timed loads, oldest first: uncooked loads put in place and runtime bundles opened, each with its tick. What a replay hands og.load.replayCompletions to finish each at the same tick. og replay --record keeps it in the trace.

```ts
og.load.completions(world: World): readonly LoadCompletion[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `readonly LoadCompletion[]`.

Binding symbol `og_load_completions` · publish builds: kept

```rust
/// The world's journal of host-timed loads, oldest first: uncooked loads put in place and runtime bundles opened, each with its tick. What a replay hands og.load.replayCompletions to finish each at the same tick. og replay --record keeps it in the trace.
pub fn completions(
    /// The world.
    world: World,
) -> List<LoadCompletion> {
}
```

<sub>Module `load` line 1041</sub>
