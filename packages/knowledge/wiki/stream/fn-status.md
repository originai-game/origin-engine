<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="fn-status"></a>

### `og.stream.status`

One streaming group's state. Its ready field is a nondeterministic presentation query: worker progress, not simulation state. Never drive gameplay from ready; Resident and StreamEvent describe pack readiness, not texture completion.

```ts
og.stream.status(world: World, group: string): Result<StreamStatus>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `group` | `string` | no | The group's name, as its scene declares it. |

**Returns** `Result<StreamStatus>`: Refused for a group no scene declares.

Binding symbol `og_stream_status` · publish builds: kept

```rust
/// One streaming group's state. Its ready field is a nondeterministic presentation query: worker progress, not simulation state. Never drive gameplay from ready; Resident and StreamEvent describe pack readiness, not texture completion.
#[og::returns("Refused for a group no scene declares.")]
pub fn status(
    /// The world.
    world: World,
    /// The group's name, as its scene declares it.
    group: String,
) -> Result<StreamStatus> {
}
```

<sub>Module `stream` line 164</sub>
