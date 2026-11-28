<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-formatDuration"></a>

### `og.i18n.formatDuration`

A length of time as a clock face, `1:02:03` from an hour and `2:05` below, in the locale's digits; whole seconds, rounded down. og.ui's `duration` and `clock` formats are the in-document equivalents.

```ts
og.i18n.formatDuration(world: World, seconds: number, style?: DurationStyle): string
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world (its active locale). |
| `seconds` | `number` | no | The length in seconds; negative is written with a minus. |
| `style` | `DurationStyle` | yes | Clock face (default) or a narrow cooldown label. |

**Returns** `string`.

Binding symbol `og_i18n_format_duration` · publish builds: kept

```rust
/// A length of time as a clock face, `1:02:03` from an hour and `2:05` below, in the locale's digits; whole seconds, rounded down. og.ui's `duration` and `clock` formats are the in-document equivalents.
pub fn formatDuration(
    /// The world (its active locale).
    world: World,
    /// The length in seconds; negative is written with a minus.
    seconds: f64,
    /// Clock face (default) or a narrow cooldown label.
    #[og::optional]
    style: DurationStyle,
) -> String {
}
```

<sub>Module `i18n` line 197</sub>
