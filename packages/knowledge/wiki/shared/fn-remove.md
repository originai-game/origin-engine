<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="fn-remove"></a>

### `og.shared.remove`

Remove a shared object near this visitor: its og.SharedObject entity despawns for everyone near it.

```ts
og.shared.remove(world: World, key: string, expect: number | null): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `key` | `string` | no | The object's key. |
| `expect` | `number \| null` | no | Only while it has this version; null: whatever it has. |

**Returns** `Result<number>`: The op's number (og.SharedOpAnswered.op). Refused without a joined session or for a key that is not one.

Binding symbol `og_shared_remove` · publish builds: kept

```rust
/// Remove a shared object near this visitor: its og.SharedObject entity despawns for everyone near it.
#[og::returns(
    "The op's number (og.SharedOpAnswered.op). Refused without a joined session or for a key that is not one."
)]
pub fn remove(
    /// The world.
    world: World,
    /// The object's key.
    key: String,
    /// Only while it has this version; null: whatever it has.
    expect: Option<u32>,
) -> Result<u32> {
}
```

<sub>Module `shared` line 347</sub>
