<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-entitlements"></a>

### `og.platform.entitlements`

What the player owns in this game, as the host knows it: durables, active subscriptions and consumables not yet consumed.

```ts
og.platform.entitlements(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`: The answer's data is `{ entitlements: [{ purchase, product, kind, quantity, expires }] }`, expires UTC milliseconds for a subscription, null otherwise.

Binding symbol `og_platform_entitlements` · publish builds: kept

```rust
/// What the player owns in this game, as the host knows it: durables, active subscriptions and consumables not yet consumed.
#[og::returns(
    "The answer's data is `{ entitlements: [{ purchase, product, kind, quantity, expires }] }`, expires UTC milliseconds for a subscription, null otherwise."
)]
pub fn entitlements(
    /// The world.
    world: World,
) -> u32 {
}
```

<sub>Module `platform` line 479</sub>
