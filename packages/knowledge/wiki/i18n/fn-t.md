<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-t"></a>

### `og.i18n.t`

A key's message in the active locale, formatted with its arguments; a key no table has answers the key itself and logs one warning.

Also known as: translate, localised string, localized text, gettext, Godot tr, Unity LocalizedString, translation key

```ts
og.i18n.t(world: World, key: string, args?: WireValue): string
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `key` | `string` | no | The key, such as `menu.start`. |
| `args` | `WireValue` | yes | The arguments: an object of strings and numbers, `{ count: 3, name: "Kai" }`. |

**Returns** `string`.

Binding symbol `og_i18n_t` · publish builds: kept

```rust
/// A key's message in the active locale, formatted with its arguments; a key no table has answers the key itself and logs one warning.
#[og::aliases(
    "translate, localised string, localized text, gettext, Godot tr, Unity LocalizedString, translation key"
)]
pub fn t(
    /// The world.
    world: World,
    /// The key, such as `menu.start`.
    key: String,
    /// The arguments: an object of strings and numbers, `{ count: 3, name: "Kai" }`.
    #[og::optional]
    args: WireValue,
) -> String {
}
```

<sub>Module `i18n` line 96</sub>
