<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-saveSlot"></a>

### `og.platform.saveSlot`

Save a long text under a slot, in as many store keys as it needs, with one request. The parts go in the bank of keys the slot's last save did not use (`<slot>.a*` or `<slot>.b*`), then the manifest (`<slot>`: the bank, the part count, the length, a checksum and `meta`) is written last, at the revision read before: a save cut short leaves the last one whole, and another device's save landing meanwhile is a conflict, never a mix. A slot takes at most 17 keys (two banks and the manifest).

```ts
og.platform.saveSlot(world: World, desc?: SaveSlotDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `SaveSlotDesc` | yes | The slot, the text and what a title shows of it. |

**Returns** `Result<number>`: Refused for a malformed slot name, a text over 512 KiB or a meta over 4 KiB. Answered once the manifest is written: data `{ slot, parts, bytes, revision }`; an error is the first refused part's or the manifest's (`conflict`: another save of the slot landed; the slot holds that one).

Binding symbol `og_platform_save_slot` · publish builds: kept

```rust
/// Save a long text under a slot, in as many store keys as it needs, with one request. The parts go in the bank of keys the slot's last save did not use (`<slot>.a*` or `<slot>.b*`), then the manifest (`<slot>`: the bank, the part count, the length, a checksum and `meta`) is written last, at the revision read before: a save cut short leaves the last one whole, and another device's save landing meanwhile is a conflict, never a mix. A slot takes at most 17 keys (two banks and the manifest).
#[og::returns(
    "Refused for a malformed slot name, a text over 512 KiB or a meta over 4 KiB. Answered once the manifest is written: data `{ slot, parts, bytes, revision }`; an error is the first refused part's or the manifest's (`conflict`: another save of the slot landed; the slot holds that one)."
)]
pub fn saveSlot(
    /// The world.
    world: World,
    /// The slot, the text and what a title shows of it.
    desc: SaveSlotDesc,
) -> Result<u32> {
}
```

<sub>Module `platform` line 378</sub>
