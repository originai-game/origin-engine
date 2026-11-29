# Abilities

Real-stack `og.systems.abilities` coverage: dash charges, a mana-cost fireball,
stats and stacked/refreshed/strongest statuses. `src/main.ts` owns numbers and
probe commands; `tests/abilities.og.ts` checks recharge, costs, status effects
and repeat-run determinism. No rendering or art is required.

Run `og test tests/fixtures/abilities` from repository root.
