# TypeScript startup fixture

Exercises checked project bootstrap, imported helper dependencies, two content
namespaces, field cooking, scene selection and native startup. Authored
`og-project.json` is only the engine pin; check/cook must not rewrite it.

`tests/support/ts-startup.ts` checks the configured seed/tick/scene, stepped
state and snapshot behavior using the real host. Build the engine/native addon
first and run it from repository root with the matching `OG_BIN` and
`OG_NATIVE_ADDON`. This is no-render functional coverage, not GPU or web parity.
