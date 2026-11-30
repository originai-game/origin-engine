<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-data"></a>

### `og.load.data`

Read a file of a content catalog at run time: static, versioned content the game's host publishes (a world's index pages, a shared level), well past a store value's 64 KiB. The file is read from the host's content base against its version manifest's integrity; game code names no URL. The handle is pending, then ready (og.load.dataJson, og.load.dataBytes) or failed, og.load.error starting with its reason.

Completion is host input, journaled with its tick and integrity, so a replay reads the same bytes in at the same tick. og.load.release frees it.

```ts
og.load.data(world: World, desc?: DataDesc): Result<Asset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `desc` | `DataDesc` | yes | The file and how to read it. |

**Returns** `Result<Asset>`: The handle (pending), or why it was refused now: a malformed catalog, version or path.

Binding symbol `og_load_data` · publish builds: kept

```rust
/// Read a file of a content catalog at run time: static, versioned content the game's host publishes (a world's index pages, a shared level), well past a store value's 64 KiB. The file is read from the host's content base against its version manifest's integrity; game code names no URL. The handle is pending, then ready (og.load.dataJson, og.load.dataBytes) or failed, og.load.error starting with its reason.
/// Completion is host input, journaled with its tick and integrity, so a replay reads the same bytes in at the same tick. og.load.release frees it.
#[og::returns(
    "The handle (pending), or why it was refused now: a malformed catalog, version or path."
)]
pub fn data(
    /// The world that owns the asset.
    world: World,
    /// The file and how to read it.
    desc: DataDesc,
) -> Result<Asset> {
}
```

<sub>Module `load` line 955</sub>
