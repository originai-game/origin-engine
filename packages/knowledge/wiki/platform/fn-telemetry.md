<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-telemetry"></a>

### `og.platform.telemetry`

Record a game event for the game's analytics.

```ts
og.platform.telemetry(world: World, name: string, attrs?: WireValue): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `name` | `string` | no | The event: `level.started`, `level.completed`, `boss.defeated` (letters, digits, `.`, `_`; the Player files it as `game.custom.<name>`). |
| `attrs` | `WireValue` | yes | Its attributes: an object of at most 16 strings (up to 512 characters), numbers, booleans or null, keys a lowercase letter then letters, digits and `_`. |

**Returns** `Result<void>`: Refused for a malformed name or attributes. Fire and forget: nothing answers.

Binding symbol `og_platform_telemetry` · publish builds: kept

```rust
/// Record a game event for the game's analytics.
#[og::returns("Refused for a malformed name or attributes. Fire and forget: nothing answers.")]
pub fn telemetry(
    /// The world.
    world: World,
    /// The event: `level.started`, `level.completed`, `boss.defeated` (letters, digits, `.`, `_`; the Player files it as `game.custom.<name>`).
    name: String,
    /// Its attributes: an object of at most 16 strings (up to 512 characters), numbers, booleans or null, keys a lowercase letter then letters, digits and `_`.
    #[og::optional]
    attrs: WireValue,
) -> Result<Void> {
}
```

<sub>Module `platform` line 322</sub>
