<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-locale"></a>

### `og.i18n.locale`

The requested and active locales, the direction and the font chain.

```ts
og.i18n.locale(world: World): LocaleInfo
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `LocaleInfo`.

Binding symbol `og_i18n_locale` · publish builds: kept

```rust
/// The requested and active locales, the direction and the font chain.
pub fn locale(
    /// The world.
    world: World,
) -> LocaleInfo {
}
```

<sub>Module `i18n` line 89</sub>
