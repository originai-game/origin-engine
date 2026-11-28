<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-SaveType"></a>

### `SaveType` (struct)

A type a save holds, as it was saved.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its reflected name (`Wallet`, `og.Transform`). |
| `fields` | `readonly string[]` | `[]` | — | — | — | Its fields, in saved order. |

```rust
/// A type a save holds, as it was saved.
pub struct SaveType {
    /// Its reflected name (`Wallet`, `og.Transform`).
    pub name: String,
    /// Its fields, in saved order.
    pub fields: List<String>,
}
```

<sub>Module `world` line 51</sub>
