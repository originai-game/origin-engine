<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="fn-load"></a>

### `og.ai.load`

Load native behaviour fields compiled from a checked file.behaviour declaration. Subtrees are already inlined; loading never reads author files.

Also known as: load a behaviour tree, behaviour tree asset, state machine asset

```ts
og.ai.load(world: World, path: string): Result<BehaviourInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `string` | no | Canonical behaviour content ID, such as 'base/ai/slime'. |

**Returns** `Result<BehaviourInfo>`: Refused for a path that is not a cooked behaviour.

Binding symbol `og_ai_load` · publish builds: kept

```rust
/// Load native behaviour fields compiled from a checked file.behaviour declaration. Subtrees are already inlined; loading never reads author files.
#[og::aliases("load a behaviour tree, behaviour tree asset, state machine asset")]
#[og::returns("Refused for a path that is not a cooked behaviour.")]
pub fn load(
    /// The world.
    world: World,
    /// Canonical behaviour content ID, such as 'base/ai/slime'.
    path: String,
) -> Result<BehaviourInfo> {
}
```

<sub>Module `ai` line 239</sub>
