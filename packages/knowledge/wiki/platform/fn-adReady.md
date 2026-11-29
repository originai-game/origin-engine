<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-adReady"></a>

### `og.platform.adReady`

Ask whether an ad can be shown now, to offer a rewarded one only when there is one.

```ts
og.platform.adReady(world: World, desc?: AdDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `AdDesc` | yes | The kind and placement. |

**Returns** `Result<number>`: Refused for a malformed placement. The answer's data is `{ kind, placement, ready }`.

Binding symbol `og_platform_ad_ready` · publish builds: kept

```rust
/// Ask whether an ad can be shown now, to offer a rewarded one only when there is one.
#[og::returns(
    "Refused for a malformed placement. The answer's data is `{ kind, placement, ready }`."
)]
pub fn adReady(
    /// The world.
    world: World,
    /// The kind and placement.
    desc: AdDesc,
) -> Result<u32> {
}
```

<sub>Module `platform` line 597</sub>
