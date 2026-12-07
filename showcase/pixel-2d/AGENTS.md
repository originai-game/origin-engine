# Emberwood Cavern (`showcase/pixel-2d`)

2D lit action platformer showcasing Origin Engine's pixel look, 2D lighting, platformer controller, and reactive HUD:

- **Modern `PlatformerController`**: Dash and knockback use `velocityOp` (`"set"` / `"add"`) with coyote time, jump buffering, and air jump.
- **Named animation parameters**: `og.anim.setParams` drives the sprite graph (`speed`, `grounded`, `vy`, `attack`, `land`).
- **2D lit cavern**: `og.Lighting2D` + soft-shadow `og.Light2D` torches & lantern, parallax tilemaps, destructible crates, patrolling slimes, and pixel VFX bursts.
- **0-FFI reactive HUD**: `src/hud.tsx` reads `Runner` and `CavernRun` via `useRecord` and `useResource`.
- **Playtests**: `og test .` runs `tests/platformer.og.ts`.
