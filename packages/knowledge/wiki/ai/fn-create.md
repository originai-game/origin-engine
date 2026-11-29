<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="fn-create"></a>

### `og.ai.create`

Compile a structured behaviour now. Uses file.behaviour's definition shape, except subtree source values are canonical cooked behaviour ID strings rather than author ref tokens. Uses the same native compiler and validation as cook; no text parser.

```ts
og.ai.create(world: World, definition: WireValue): Result<BehaviourInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `definition` | `WireValue` | no | {name, keys?, routes?, root}; root is {kind:'tree',node} or {kind:'machine',initial,states}. See file:behaviour for the generated definition schema. |

**Returns** `Result<BehaviourInfo>`: Refused for invalid definitions or missing cooked subtrees.

Binding symbol `og_ai_create` · publish builds: kept

```rust
/// Compile a structured behaviour now. Uses file.behaviour's definition shape, except subtree source values are canonical cooked behaviour ID strings rather than author ref tokens. Uses the same native compiler and validation as cook; no text parser.
#[og::returns("Refused for invalid definitions or missing cooked subtrees.")]
pub fn create(
    /// The world.
    world: World,
    /// {name, keys?, routes?, root}; root is {kind:'tree',node} or {kind:'machine',initial,states}. See file:behaviour for the generated definition schema.
    definition: WireValue,
) -> Result<BehaviourInfo> {
}
```

<sub>Module `ai` line 250</sub>
