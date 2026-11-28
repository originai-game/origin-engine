<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="fn-release"></a>

### `og.stream.release`

Stop asking for a group; it unloads at the next tick boundary unless its trigger still wants it.

```ts
og.stream.release(world: World, group: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `group` | `string` | no | The group's name. |

**Returns** `Result<void>`: Refused for a group no scene declares.

Binding symbol `og_stream_release` · publish builds: kept

```rust
/// Stop asking for a group; it unloads at the next tick boundary unless its trigger still wants it.
#[og::returns("Refused for a group no scene declares.")]
pub fn release(
    /// The world.
    world: World,
    /// The group's name.
    group: String,
) -> Result<Void> {
}
```

<sub>Module `stream` line 184</sub>
