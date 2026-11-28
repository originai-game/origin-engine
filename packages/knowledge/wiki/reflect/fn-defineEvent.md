<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`reflect`](../reflect.md) · [index](../index.md)

<a id="fn-defineEvent"></a>

### `defineEvent`

Declare a reflected gameplay event. Its stable name and packed field layout identify recorded intents; changing that layout refuses old intent recordings.

```ts
defineEvent<F extends Fields>(name: string, fields: F): EventType<FieldValues<F>>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The event's unique name, PascalCase. |
| `fields` | `F` | no | The payload layout, as for defineComponent. |

**Returns** `EventType<FieldValues<F>>`: The token world.events, world.emit and input.intent take.

Binding symbol `og_reflect_define_event` · publish builds: kept

```rust
/// Declare a reflected gameplay event. Its stable name and packed field layout identify recorded intents; changing that layout refuses old intent recordings.
#[og::custom]
#[og::returns("The token world.events, world.emit and input.intent take.")]
pub fn defineEvent<F: Fields>(
    /// The event's unique name, PascalCase.
    name: String,
    /// The payload layout, as for defineComponent.
    fields: F,
) -> EventType<F> {
}
```

<sub>Module `reflect` line 102</sub>
