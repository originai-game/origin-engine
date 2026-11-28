<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-formatTime"></a>

### `og.i18n.formatTime`

A time of day in the active locale: `3:05 PM` (en), `15:05` (de).

Also known as: time of day format, 12 hour clock, 24 hour clock

```ts
og.i18n.formatTime(world: World, timeMs: number, format?: TimeFormat): string
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world (its active locale). |
| `timeMs` | `number` | no | Milliseconds since 1970-01-01 00:00 UTC, as og.platform.now and PlatformResult.time; fractions of a second are dropped. |
| `format` | `TimeFormat` | yes | The style and offset (short, UTC). |

**Returns** `string`.

Binding symbol `og_i18n_format_time` · publish builds: kept

```rust
/// A time of day in the active locale: `3:05 PM` (en), `15:05` (de).
#[og::aliases("time of day format, 12 hour clock, 24 hour clock")]
pub fn formatTime(
    /// The world (its active locale).
    world: World,
    /// Milliseconds since 1970-01-01 00:00 UTC, as og.platform.now and PlatformResult.time; fractions of a second are dropped.
    timeMs: f64,
    /// The style and offset (short, UTC).
    #[og::optional]
    format: TimeFormat,
) -> String {
}
```

<sub>Module `i18n` line 176</sub>
