<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-invites"></a>

### `og.platform.invites`

The invites to this game the player has not acted on, the one the game was opened with marked `opened`.

```ts
og.platform.invites(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`: The answer's data is `{ invites: [{ invite, from: { player, name }, payload, time, opened }] }`.

Binding symbol `og_platform_invites` · publish builds: kept

```rust
/// The invites to this game the player has not acted on, the one the game was opened with marked `opened`.
#[og::returns(
    "The answer's data is `{ invites: [{ invite, from: { player, name }, payload, time, opened }] }`."
)]
pub fn invites(
    /// The world.
    world: World,
) -> u32 {
}
```

<sub>Module `platform` line 693</sub>
