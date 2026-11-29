# Player shell

The main-thread surface around the engine Worker. [Web export](../../../docs/web-export.md)
owns hosting, Player, providers, security, telemetry and offline contracts.

| Source | Responsibility |
|---|---|
| `page.ts` | Boot, play gate, canvas, input, audio unlock and lifecycle |
| `player.ts`, `transport.ts` | Same-origin Player protocol and top-level HTTP |
| `platform.ts` | Player/provider calls, notices and local fallback |
| `wire.ts` | Origin-checked development probe bridge |
| `telemetry.ts` | Coarse field measurements and reports |
| `sw.ts` | Content-addressed offline build cache |
| `brand.ts`, `brand/`, `shell.css` | Shared brand assets and shell treatment |

Tests under `packages/engine/tests/web/` exercise the exported page and bridges.
Game code receives neither DOM access nor host credentials.
