<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`system`](../system.md) · [index](../index.md)

<a id="fn-defineHook"></a>

### `defineHook`

Declare a hook on a component; list it in GameDesc.hooks.

```ts
defineHook<C extends AnyComponent>(name: string, component: C, desc: HookDesc, run: HookRun): Hook
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The hook's unique name. |
| `component` | `C` | no | The component it reacts to. |
| `desc` | `HookDesc` | no | Add or remove, and its access. |
| `run` | `HookRun` | no | The body. |

**Returns** `Hook`.

Binding symbol `og_system_define_hook` · publish builds: kept

```rust
/// Declare a hook on a component; list it in GameDesc.hooks.
#[og::custom]
pub fn defineHook<C: AnyComponent>(
    /// The hook's unique name.
    name: String,
    /// The component it reacts to.
    component: C,
    /// Add or remove, and its access.
    desc: HookDesc,
    /// The body.
    run: HookRun,
) -> Hook {
}
```

<sub>Module `system` line 100</sub>
