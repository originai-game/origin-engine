<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`reflect`](../reflect.md) · [index](../index.md)

<a id="fn-defineResource"></a>

### `defineResource`

Declare a resource: a reflected singleton, such as a tuning table. Its fields start at their defaults.

```ts
defineResource<F extends Fields>(name: string, fields: F): ResourceType<F>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The resource's unique name, PascalCase. |
| `fields` | `F` | no | The layout, as for defineComponent. |

**Returns** `ResourceType<F>`: The token `world.resource` and system declarations take.

Binding symbol `og_reflect_define_resource` · publish builds: kept

```rust
/// Declare a resource: a reflected singleton, such as a tuning table. Its fields start at their defaults.
#[og::custom]
#[og::returns("The token `world.resource` and system declarations take.")]
pub fn defineResource<F: Fields>(
    /// The resource's unique name, PascalCase.
    name: String,
    /// The layout, as for defineComponent.
    fields: F,
) -> ResourceType<F> {
}
```

<sub>Module `reflect` line 125</sub>
