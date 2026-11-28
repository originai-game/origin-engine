<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`system`](../system.md) · [index](../index.md)

<a id="type-Hook"></a>

### `Hook` (interface)

A declared hook.

```rust
/// A declared hook.
#[og::custom]
pub trait Hook {
  // members follow, each quoted below
```

<sub>Module `system` line 92</sub>

<a id="member-Hook-name"></a>

#### `Hook.name` (property)

The hook's unique name.

```ts
readonly name: string
```

Binding symbol `og_hook_get_name` · publish builds: kept

```rust
/// The hook's unique name.
#[og::prop]
const name: String;
```

<sub>Module `system` line 95</sub>
