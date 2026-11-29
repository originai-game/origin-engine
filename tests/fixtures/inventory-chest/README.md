# Inventory chest

Real-stack `og.systems.inventory` coverage: a row-backed item table, bag,
chest and pickups. `tests/chest.og.ts` drives collection, refused overfill,
deposit, split/merge, crafting and seeded loot. `src/main.ts` asserts item
conservation, stack limits and slot ownership and owns all numbers.

Run `og test tests/fixtures/inventory-chest` from repository root. No frames.
