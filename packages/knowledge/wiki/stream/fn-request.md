<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="fn-request"></a>

### `og.stream.request`

Ask for a group (any trigger) until og.stream.release: it loads from the next tick boundary, within the budget by its priority.

```ts
og.stream.request(world: World, group: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `group` | `string` | no | The group's name. |

**Returns** `Result<void>`: Refused for a group no scene declares.

Binding symbol `og_stream_request` · publish builds: kept

```rust
/// Ask for a group (any trigger) until og.stream.release: it loads from the next tick boundary, within the budget by its priority.
#[og::returns("Refused for a group no scene declares.")]
pub fn request(
    /// The world.
    world: World,
    /// The group's name.
    group: String,
) -> Result<Void> {
}
```

<sub>Module `stream` line 174</sub>
