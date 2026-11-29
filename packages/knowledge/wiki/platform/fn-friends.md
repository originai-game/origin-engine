<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-friends"></a>

### `og.platform.friends`

The player's friends, those playing this game first.

```ts
og.platform.friends(world: World, desc?: FriendsDesc): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `FriendsDesc` | yes | How many. |

**Returns** `number`: The answer's data is `{ friends: [{ player, name, online, playing }] }`, ids scoped to this game; `unauthorized` for a guest.

Binding symbol `og_platform_friends` · publish builds: kept

```rust
/// The player's friends, those playing this game first.
#[og::returns(
    "The answer's data is `{ friends: [{ player, name, online, playing }] }`, ids scoped to this game; `unauthorized` for a guest."
)]
pub fn friends(
    /// The world.
    world: World,
    /// How many.
    #[og::optional]
    desc: FriendsDesc,
) -> u32 {
}
```

<sub>Module `platform` line 667</sub>
