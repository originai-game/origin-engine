# Interact house

Real-stack `og.systems.interact` coverage: a held door action opens a navmesh
off-mesh link, levers exercise focus/occlusion, and a grabbed/thrown crate
activates a pressure plate and gate. `src/main.ts` owns rules and numbers;
`tests/house.og.ts` drives the walk and checks repeat-run determinism.

Run `og test tests/fixtures/interact-house` from repository root.
