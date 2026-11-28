<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-load"></a>

### `og.i18n.load`

Load a cooked string table; the active locale is negotiated again.

```ts
og.i18n.load(world: World, path: string): Result<LocaleInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `string` | no | The table's canonical output ID, such as `base/strings/ja`. |

**Returns** `Result<LocaleInfo>`: Refused for a path that is not a cooked string table, or a font of its chain that is not cooked.

Binding symbol `og_i18n_load` · publish builds: kept

```rust
/// Load a cooked string table; the active locale is negotiated again.
#[og::returns(
    "Refused for a path that is not a cooked string table, or a font of its chain that is not cooked."
)]
pub fn load(
    /// The world.
    world: World,
    /// The table's canonical output ID, such as `base/strings/ja`.
    path: String,
) -> Result<LocaleInfo> {
}
```

<sub>Module `i18n` line 65</sub>
