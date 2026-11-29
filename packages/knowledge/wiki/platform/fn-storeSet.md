<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-storeSet"></a>

### `og.platform.storeSet`

Write one key of the player's store for this game; with a revision, only if nobody wrote it since (another device, another tab).

Also known as: cloud save, save data, persist key value, Steam Cloud write

```ts
og.platform.storeSet(world: World, desc?: StoreSetDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `StoreSetDesc` | yes | The key, the value and the revision it must be at. |

**Returns** `Result<number>`: Refused for a malformed key or a value over 64 KiB. The answer's data is `{ key, revision }` (the new revision); `conflict` when the key moved past desc.revision.

Binding symbol `og_platform_store_set` · publish builds: kept

```rust
/// Write one key of the player's store for this game; with a revision, only if nobody wrote it since (another device, another tab).
#[og::aliases("cloud save, save data, persist key value, Steam Cloud write")]
#[og::returns(
    "Refused for a malformed key or a value over 64 KiB. The answer's data is `{ key, revision }` (the new revision); `conflict` when the key moved past desc.revision."
)]
pub fn storeSet(
    /// The world.
    world: World,
    /// The key, the value and the revision it must be at.
    desc: StoreSetDesc,
) -> Result<u32> {
}
```

<sub>Module `platform` line 253</sub>
