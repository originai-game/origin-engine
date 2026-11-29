# Vehicle terrain

A raycast vehicle on cooked heightfield terrain with chase camera, speed HUD,
tyre smoke, skid decals and speed-driven audio. `src/main.ts` owns the rules;
`tests/drive.og.ts` drives acceleration/handbrake and captures the slide.

Engine browser reference and presentation tests reuse this moving scene for
host coverage, frame scheduling, snapshot/restore and rollback checks.
Run `og test tests/fixtures/vehicle-terrain` from repository root.
[CI](../../../docs/ci.md#the-gpu-host) owns frame-review requirements.
