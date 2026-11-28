<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-formatDate"></a>

### `og.i18n.formatDate`

A date in the active locale, in the style asked for: `Nov 2, 2026` (en), `02.11.2026` (de).

```ts
og.i18n.formatDate(world: World, timeMs: number, format?: DateFormat): string
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world (its active locale). |
| `timeMs` | `number` | no | Milliseconds since 1970-01-01 00:00 UTC, as og.platform.now and PlatformResult.time; fractions of a second are dropped. |
| `format` | `DateFormat` | yes | The style and offset (medium, UTC). |

**Returns** `string`.

Binding symbol `og_i18n_format_date` · publish builds: kept

```rust
/// A date in the active locale, in the style asked for: `Nov 2, 2026` (en), `02.11.2026` (de).
pub fn formatDate(
    /// The world (its active locale).
    world: World,
    /// Milliseconds since 1970-01-01 00:00 UTC, as og.platform.now and PlatformResult.time; fractions of a second are dropped.
    timeMs: f64,
    /// The style and offset (medium, UTC).
    #[og::optional]
    format: DateFormat,
) -> String {
}
```

<sub>Module `i18n` line 164</sub>
