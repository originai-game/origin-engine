# @origingame/engine-knowledge

API reference, catalogues and scaffold payload shipped inside the engine.
The engine ships no skills or author guides; agents query `og api find` and
`og api show`. [`knowledge.json`](knowledge.json) owns platform mount paths.

| Content | Owner and destination |
|---|---|
| `wiki/` | Generated from IDL, reflected author inputs and TSX; read by `og api`, not mounted |
| `looks/catalogue.json`, `presets/`, `previews/` | Creation/brief data read from the installed engine |
| `vfx/catalogue.json` | Generated API output mounted at `game/vfx/catalogue.json` |
| `scaffold/` and create's `template/` | Mounted at `game-scaffold/origin-engine-ts/` |

## Platform contracts

[`scripts/mount.ts`](scripts/mount.ts) exports `installed`, `mount`, `summary`.
[`scripts/lib.ts`](scripts/lib.ts) exports `payload`, `defaultRoots`, `PayloadFile`
and `Roots`. The platform can mount the payload or read its production paths,
sources and bytes directly from the matching installed engine.
Mount owns only the scaffold directory and the single VFX catalogue, removes
obsolete owned files, and leaves other platform knowledge alone. `--check`
writes nothing. These signatures and current document shapes are contracts;
product versions do not select alternate schema readers.

## Briefs

[`scripts/brief.ts`](scripts/brief.ts) owns exact signatures and typed results,
re-exported by `@origingame/create-game`:

- `presetLook`: a checked embedded preset, no game required.
- `readLook`: checked project identity/profile via `og inspect project --json`, then the
  successful cook's `.og/cook/look.json` report. Missing/stale reports fail with
  preparation diagnostics. Lookless games need no report.
- `artBrief`: pure compilation of a look, asset kind, subject and accepted
  references into image/model/UI requirements.
- `readAudioChoices`, `audioBrief`: music/effect requests and procedural stand-ins.
- `rigParts`: the layered-art requirements for rig templates.

Project adapters require the matching `og` on PATH or `OG_BIN`; they do not
evaluate project TS in Bun. Preset/brief functions need no executable.
[Art](../../docs/art.md) owns conformance and generation boundaries.

## Validation and generation

```sh
bun scripts/validate.ts
bun test
```

Validation checks the platform payload's paths, text encoding, scaffold pins
and binary asset resolution. It does not lint prose or inspect generated wiki,
catalogue, preset or API outputs. Mounting and bundle export refuse broken
payloads before execution.
`rules/platform.json` records source locations; `scripts/sync-rules.ts` refreshes
it from a platform checkout. `validate.ts --bundle` prints `{ files }`.
The engine build runs `og api gen` for reference, preset and VFX outputs at
their published paths. They are ignored build products, not committed files;
`og api check` validates their inputs. Never edit generated wiki or preset JSON
by hand.
