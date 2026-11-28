<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-info"></a>

### `og.platform.info`

What answers platform calls here, and what it answers.

```ts
og.platform.info(world: World): PlatformInfo
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `PlatformInfo`.

Binding symbol `og_platform_info` · publish builds: kept

```rust
/// What answers platform calls here, and what it answers.
pub fn info(
    /// The world.
    world: World,
) -> PlatformInfo {
}
```

<sub>Module `platform` line 673</sub>
