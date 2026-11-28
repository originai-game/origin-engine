<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-setLocale"></a>

### `og.i18n.setLocale`

Ask for a locale (a player's choice in settings); the active one is the best table for it.

Also known as: language, change language, locale, localisation, localization, Godot TranslationServer.set_locale

```ts
og.i18n.setLocale(world: World, locale: string): LocaleInfo
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `locale` | `string` | no | A BCP 47 tag: `ja`, `zh-CN`, `ar-EG`. |

**Returns** `LocaleInfo`.

Binding symbol `og_i18n_set_locale` · publish builds: kept

```rust
/// Ask for a locale (a player's choice in settings); the active one is the best table for it.
#[og::aliases(
    "language, change language, locale, localisation, localization, Godot TranslationServer.set_locale"
)]
pub fn setLocale(
    /// The world.
    world: World,
    /// A BCP 47 tag: `ja`, `zh-CN`, `ar-EG`.
    locale: String,
) -> LocaleInfo {
}
```

<sub>Module `i18n` line 77</sub>
