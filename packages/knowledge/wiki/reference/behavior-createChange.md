<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="behavior-createChange"></a>
### `createChange`

A change function for a primitive's api (ui-sdk's `createChange`): every change a player sees goes through it. `change(key, value, { reason })` calls the option `on<Key>Change(value, details)`; unless that cancels it, an uncontrolled key (its option left out) takes the value in state, and a controlled one waits for the game to pass it back. Answers whether the change went through. A value equal to the current one is no change. Its details always carry an event: the input's, else `apiEvent`'s.

`import { createChange } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/change.ts`).

```ts
createChange<O extends object, S extends object>(context: PrimitiveContext<O, S>)
```
