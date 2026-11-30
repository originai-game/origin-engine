<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-lookInfo"></a>

### `og.load.lookInfo`

What a loaded look holds and sets.

```ts
og.load.lookInfo(world: World, look: Look): Result<LookInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the look. |
| `look` | `Look` | no | The look. |

**Returns** `Result<LookInfo>`: Refused for a look not loaded in this world.

Binding symbol `og_load_look_info` · publish builds: kept

```rust
/// What a loaded look holds and sets.
#[og::returns("Refused for a look not loaded in this world.")]
pub fn lookInfo(
    /// The world that owns the look.
    world: World,
    /// The look.
    look: Look,
) -> Result<LookInfo> {
}
```

<sub>Module `load` line 601</sub>
