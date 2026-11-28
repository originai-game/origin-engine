<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`system`](../system.md) · [index](../index.md)

<a id="fn-defineSystem"></a>

### `defineSystem`

Declare a system: the game's code that runs every tick (movement, AI, scoring), with the components it reads and writes and its order among the other systems. List it in GameDesc.systems.

Also known as: update loop, Update, _process, per-tick logic, ECS system, game loop

```ts
defineSystem(name: string, desc: SystemDesc, run: SystemRun): System
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The system's unique name, PascalCase. |
| `desc` | `SystemDesc` | no | Reads, writes and order. |
| `run` | `SystemRun` | no | The body. |

**Returns** `System`.

Binding symbol `og_system_define_system` · publish builds: kept

```rust
/// Declare a system: the game's code that runs every tick (movement, AI, scoring), with the components it reads and writes and its order among the other systems. List it in GameDesc.systems.
#[og::aliases("update loop, Update, _process, per-tick logic, ECS system, game loop")]
#[og::custom]
pub fn defineSystem(
    /// The system's unique name, PascalCase.
    name: String,
    /// Reads, writes and order.
    desc: SystemDesc,
    /// The body.
    run: SystemRun,
) -> System {
}
```

<sub>Module `system` line 140</sub>
