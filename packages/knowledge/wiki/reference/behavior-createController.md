<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createController"></a>
### `createController`

A handle the game passes as a primitive's `controller` option, to call its api from outside it (ui-sdk's `createController`): `ctrl.call` runs once the primitive mounts, and is a no-op before.

`import { createController } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/change.ts`).

```ts
createController<A extends object>()
```
