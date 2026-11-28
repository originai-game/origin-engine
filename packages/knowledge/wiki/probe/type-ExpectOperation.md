<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ExpectOperation"></a>

### `ExpectOperation` (struct)

The expect operation's payload.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `what` | `string` | `""` | — | — | — | The expectation, as after `expect:` in a script, such as `state:started==true`. |

```rust
/// The expect operation's payload.
pub struct ExpectOperation {
    /// The expectation, as after `expect:` in a script, such as `state:started==true`.
    pub what: String,
}
```

<sub>Module `probe` line 178</sub>
