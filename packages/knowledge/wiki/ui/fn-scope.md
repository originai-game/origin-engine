<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="fn-scope"></a>

### `og.ui.scope`

Named svelte/store-compatible presentation data, owned by TypeScript on the same signals graph as TSX. Only source-value OGWire checkpoints enter Rust; derived callbacks and subscriptions stay in TypeScript.

```ts
og.ui.scope(world: World, id: string): UiScope
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the presentation checkpoint. |
| `id` | `string` | no | An explicit, nonempty stable scope name. |

**Returns** `UiScope`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Named svelte/store-compatible presentation data, owned by TypeScript on the same signals graph as TSX. Only source-value OGWire checkpoints enter Rust; derived callbacks and subscriptions stay in TypeScript.
#[og::host(false)]
pub fn scope(
    /// The world that owns the presentation checkpoint.
    world: World,
    /// An explicit, nonempty stable scope name.
    id: String,
) -> UiScope {
}
```

<sub>Module `ui` line 699</sub>
