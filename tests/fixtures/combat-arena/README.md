# Combat arena

Real-stack `og.systems.combat` coverage: a blade, hurt volume, three linked
moves, buffered attacks, invulnerability, death and cancelable recovery.
`src/main.ts` owns numbers and Dodge rules. `tests/combo.og.ts` drives the
combo and checks repeat-run determinism.

Run `og test tests/fixtures/combat-arena` from repository root.
