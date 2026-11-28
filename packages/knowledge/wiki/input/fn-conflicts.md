<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-conflicts"></a>

### `og.input.conflicts`

What a rebinding would share a control with, changing nothing.

```ts
og.input.conflicts(world: World, desc?: RebindDesc): Result<readonly BindingConflict[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `RebindDesc` | yes | The rebinding. |

**Returns** `Result<readonly BindingConflict[]>`.

Binding symbol `og_input_conflicts` · publish builds: kept

```rust
/// What a rebinding would share a control with, changing nothing.
pub fn conflicts(
    /// The world.
    world: World,
    /// The rebinding.
    desc: RebindDesc,
) -> Result<List<BindingConflict>> {
}
```

<sub>Module `input` line 538</sub>
