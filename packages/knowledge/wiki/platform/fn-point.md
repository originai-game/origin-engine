<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-point"></a>

### `og.platform.point`

Ask for Origin Point for something the player did.

```ts
og.platform.point(world: World, desc?: PointDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `PointDesc` | yes | Why and how many. |

**Returns** `Result<number>`: Refused for a reason outside 1 to 64 of letters, digits, `.`, `_` and `-`. The answer's data is `{ granted, balance }`; under a Player today always `{ granted: 0, balance: null }` (the platform grants nothing until a release carries an approved point policy), locally the amount asked.

Binding symbol `og_platform_point` · publish builds: kept

```rust
/// Ask for Origin Point for something the player did.
#[og::returns(
    "Refused for a reason outside 1 to 64 of letters, digits, `.`, `_` and `-`. The answer's data is `{ granted, balance }`; under a Player today always `{ granted: 0, balance: null }` (the platform grants nothing until a release carries an approved point policy), locally the amount asked."
)]
pub fn point(
    /// The world.
    world: World,
    /// Why and how many.
    desc: PointDesc,
) -> Result<u32> {
}
```

<sub>Module `platform` line 335</sub>
