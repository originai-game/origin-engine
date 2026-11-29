<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-storeGet"></a>

### `og.platform.storeGet`

Read one key of the player's store for this game.

Also known as: cloud load, read save data, key value read

```ts
og.platform.storeGet(world: World, key: string): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `key` | `string` | no | The key. |

**Returns** `Result<number>`: Refused for a malformed key. The answer's data is `{ key, value, revision }` (value null and revision 0 for a key never written).

Binding symbol `og_platform_store_get` · publish builds: kept

```rust
/// Read one key of the player's store for this game.
#[og::aliases("cloud load, read save data, key value read")]
#[og::returns(
    "Refused for a malformed key. The answer's data is `{ key, value, revision }` (value null and revision 0 for a key never written)."
)]
pub fn storeGet(
    /// The world.
    world: World,
    /// The key.
    key: String,
) -> Result<u32> {
}
```

<sub>Module `platform` line 240</sub>
