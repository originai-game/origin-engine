use super::*;
use std::path::Path;

#[test]
fn detects_undeclared_component_resource_and_commands_access() {
    let src = r#"
const EXTRA_WRITES = [og.Velocity] as const;

function applyDamage(world: any, e: any) {
  world.set(e, og.Health, { hp: 0 });
}

export const Combat = og.defineSystem({
  name: "combat",
  queries: {
    hero: { all: [Knight, og.Transform], write: [og.Transform] },
  },
  access: {
    write: [...EXTRA_WRITES],
    resources: [Fight],
  },
  commands: false,
  run({ world, commands, e }) {
    world.get(e, og.Transform);
    world.set(e, og.Velocity, { v: [0, 0, 0] });
    world.get(e, Armor);
    applyDamage(world, e);
    const f = world.resource(Fight);
    f.combo = 2;
    world.resource(Score);
    commands.spawn();
  },
});
"#;
    let findings = check_source(Path::new("src/combat.ts"), src);
    let msgs: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert!(
        msgs.iter().any(|m| m.contains("Armor")),
        "missing Armor read: {msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("og.Health")),
        "missing 2-hop helper og.Health write: {msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("mutates resource Fight")),
        "missing Fight resourcesWrite: {msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("Score")),
        "missing Score resource read: {msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("commands.spawn")),
        "missing commands:false violation: {msgs:?}"
    );
    assert!(
        !msgs
            .iter()
            .any(|m| m.contains("og.Transform") || m.contains("og.Velocity")),
        "unexpected false positive: {msgs:?}"
    );
}

#[test]
fn conservative_skips_dynamic_component_parameters() {
    let src = r#"
function readDynamic(world: any, e: any, comp: any) {
  return world.get(e, comp);
}
export const Clean = og.defineSystem({
  name: "clean",
  access: { read: [og.Transform] },
  run({ world, e }) {
    world.get(e, og.Transform);
    readDynamic(world, e, dynamicVar);
  },
});
"#;
    let findings = check_source(Path::new("src/clean.ts"), src);
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn detects_nondeterministic_rng_and_wall_clock_in_define_system() {
    let src = r#"
import { defineSystem, og } from "@origingame/engine";
const outside = Math.random() + Date.now() + performance.now();
export const bad = defineSystem({
  name: "bad",
  run() {
    const a = Math.random();
    const b = Date.now();
    const c = performance.now();
    const d = new Date();
    void (a + b + c + d.getTime() + outside);
  },
});
"#;
    let findings = check_source(Path::new("src/nondet.ts"), src);
    assert_eq!(
        findings.len(),
        4,
        "expected 4 OG9121 findings: {findings:?}"
    );
    assert!(findings.iter().all(|f| f.code == DETERMINISM_CODE));
}
