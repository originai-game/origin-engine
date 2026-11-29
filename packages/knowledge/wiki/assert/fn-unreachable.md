<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="fn-unreachable"></a>

### `og.assert.unreachable`

This line never runs: running it is a violation.

```ts
og.assert.unreachable(name: string, details?: WireValue | null): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | What reaching it would mean: `fell through the floor`. |
| `details` | `WireValue \| null` | yes | Values worth seeing when it does. |

**Returns** `void`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// This line never runs: running it is a violation.
#[og::host(false)]
pub fn unreachable(
    /// What reaching it would mean: `fell through the floor`.
    name: String,
    /// Values worth seeing when it does.
    #[og::optional]
    details: Option<WireValue>,
) {
}
```

<sub>Module `assert` line 273</sub>
