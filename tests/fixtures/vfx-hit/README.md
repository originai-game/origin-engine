# VFX hit and heal

Two checked composed effects in `content/fx/`: a heavy hit and a heal.
`hit` and `heal` spawn them; authored timelines own their events and timing.
`textures.ts` prepares their textures.

`tests/hit.og.ts` and `tests/heal.og.ts` check events and capture the effects.
Run `og test tests/fixtures/vfx-hit` from repository root;
[CI](../../../docs/ci.md#the-gpu-host) owns frame-review requirements.
