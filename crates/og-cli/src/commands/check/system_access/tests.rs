use super::*;
use std::path::Path;

fn messages(findings: &[AccessFinding]) -> Vec<&str> {
    findings.iter().map(|f| f.message.as_str()).collect()
}

/// What a game writes: `defineSystem(name, desc, run)`, its reads and writes naming components,
/// resources and events alike, its calls wrapped in a `must`.
#[test]
fn a_system_is_held_to_the_reads_and_writes_it_declares() {
    let src = r#"
import { defineSystem, og, type Entity, type World } from "@origingame/engine";
const MOVING = [og.Velocity] as const;

function stagger(world: World, e: Entity, ticks: number): void {
  must(world.set(e, og.Hurt, { staggeredUntil: world.tick + ticks }));
}

export const Brain = defineSystem(
  "Brain",
  { reads: [og.Parried, og.Hurt, Knight], writes: [og.Transform, ...MOVING, Fight], after: ["og.combat"] },
  (_q, time, world) => {
    const e = world.find("foe")!;
    must(world.get(e, og.Transform));
    must(world.set(e, og.Velocity, { linear: { x: 0, y: 0, z: 0 } }));
    must(world.get(e, Armor));
    for (const p of world.events(og.Parried)) stagger(world, p.attacker, 30);
    for (const d of world.events(og.Damaged)) void d;
    world.emit(og.Died, { entity: e });
    must(world.resource(Fight)).combo = 2;
    must(world.resource(Score));
    void world.resource(og.Time).tick;
  },
);
"#;
    let findings = check_source(Path::new("src/brain.ts"), src);
    let msgs = messages(&findings);
    for (what, part) in [
        ("an undeclared component read", "world.get(..., Armor)"),
        (
            "a helper's write to a component only read",
            "world.set(..., og.Hurt)",
        ),
        ("an undeclared event read", "world.events(og.Damaged)"),
        ("an undeclared event sent", "world.emit(og.Died"),
        ("an undeclared resource read", "resource Score"),
    ] {
        assert!(
            msgs.iter().any(|m| m.contains(part)),
            "missed {what}: {msgs:?}"
        );
    }
    assert_eq!(findings.len(), 5, "only those five: {msgs:?}");
    assert!(
        findings
            .iter()
            .all(|f| f.system == "Brain" && f.code == CODE)
    );
}

#[test]
fn what_cannot_be_read_here_is_not_flagged() {
    let src = r#"
import { SHARED } from "./shared.ts";
function readDynamic(world: any, e: any, comp: any) {
  return world.get(e, comp);
}
export const Clean = defineSystem("Clean", { reads: [og.Transform] }, (_q, _time, world) => {
  world.get(e, og.Transform);
  readDynamic(world, e, dynamicVar);
});
// Part of its reads is another module's list: it may well declare og.Health there.
export const Shared = defineSystem("Shared", { reads: [...SHARED] }, (_q, _time, world) => {
  world.get(e, og.Health);
});
"#;
    let findings = check_source(Path::new("src/clean.ts"), src);
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn commands_are_refused_where_the_system_declares_none() {
    let src = r#"
export const Quiet = defineSystem("Quiet", { commands: false }, (_q, _time, world, commands) => {
  commands.spawn();
});
"#;
    let findings = check_source(Path::new("src/quiet.ts"), src);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("commands.spawn"));
}

#[test]
fn a_system_that_reads_the_host_clock_or_its_own_dice_is_flagged() {
    let src = r#"
import { defineSystem, og } from "@origingame/engine";
const outside = Math.random() + Date.now() + performance.now();
export const bad = defineSystem("bad", {}, () => {
  const a = Math.random();
  const b = Date.now();
  const c = performance.now();
  const d = new Date();
  void (a + b + c + d.getTime() + outside);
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

/// An og function that lists writes (`#[og::writes]`) holds its caller to all of them.
#[test]
fn a_call_that_lists_writes_holds_its_caller_to_them() {
    let src = r#"
import { defineSystem, og } from "@origingame/engine";

export const Burn = defineSystem(
  "Burn",
  { writes: [og.Health, og.Hurt, og.Damaged, og.Died] },
  (_q, _time, world) => {
    must(og.combat.damage(world, { target: world.find("foe")!, amount: 1 }));
  },
);

export const Mend = defineSystem(
  "Mend",
  { writes: [og.Health] },
  (_q, _time, world) => {
    must(og.combat.heal(world, { target: world.find("foe")!, amount: 1 }));
  },
);
"#;
    let findings = check_source(Path::new("src/burn.ts"), src);
    let msgs = messages(&findings);
    assert_eq!(
        msgs,
        [
            "system 'Burn' calls og.combat.damage without og.Guard, og.Parried, og.PoiseBroken among its writes"
        ],
    );
}
