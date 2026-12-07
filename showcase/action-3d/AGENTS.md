# Ashfall Keep (`showcase/action-3d`)

Third-person 3D melee combat arena showcasing Origin Engine's modern API:

- **Unified bone attachments**: `og.BoneAttachment` (`{ bone: "RightHand", inheritScale: false }`) binds weapons cleanly in metres.
- **Named animation parameters**: `og.anim.setParams` drives the knight and revenant state graphs without numbered slots.
- **Decoupled multi-query systems**: `HeroCombat`, `OpponentAI`, and `CombatImpact` separate archetype queries from `access` grants.
- **0-FFI reactive HUD**: `src/hud.tsx` reads simulation state directly via `useRecord` and `useResource`; `useStore` holds shell UI state only.
- **Playtests**: `og test .` runs `tests/combat.og.ts`.
