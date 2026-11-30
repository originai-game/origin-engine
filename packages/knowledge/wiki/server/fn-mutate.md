<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="fn-mutate"></a>

### `og.server.mutate`

Call a transactional server mutation method with an automatic idempotency key.

```ts
og.server.mutate(world: World, method: string, args?: WireValue): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `method` | `string` | no | The contract mutation method name (1 to 64 of letters, digits, '.', '_' and '-'). |
| `args` | `WireValue` | yes | Method arguments; omitted sends an empty object. |

**Returns** `Result<number>`: The request number. Refused for a malformed method name, oversized arguments or too many pending calls.

Binding symbol `og_server_mutate` · publish builds: kept

```rust
/// Call a transactional server mutation method with an automatic idempotency key.
#[og::returns("The request number. Refused for a malformed method name, oversized arguments or too many pending calls.")]
pub fn mutate(
    /// The world.
    world: World,
    /// The contract mutation method name (1 to 64 of letters, digits, '.', '_' and '-').
    method: String,
    /// Method arguments; omitted sends an empty object.
    #[og::optional]
    args: WireValue,
) -> Result<u32> {
}
```

<sub>Module `server` line 174</sub>
