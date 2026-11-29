<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-storeList"></a>

### `og.platform.storeList`

The keys of the player's store and their revisions.

```ts
og.platform.storeList(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`: The answer's data is `{ keys: [{ key, revision }] }`.

Binding symbol `og_platform_store_list` · publish builds: kept

```rust
/// The keys of the player's store and their revisions.
#[og::returns("The answer's data is `{ keys: [{ key, revision }] }`.")]
pub fn storeList(
    /// The world.
    world: World,
) -> u32 {
}
```

<sub>Module `platform` line 279</sub>
