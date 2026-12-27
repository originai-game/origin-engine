use super::*;
use std::path::Path;

fn messages(findings: &[AccessFinding]) -> Vec<&str> {
    findings.iter().map(|f| f.message.as_str()).collect()
}

fn check_source(path: &Path, source: &str) -> Vec<AccessFinding> {
    check_sources(Path::new(""), &[(path, source)])
        .into_iter()
        .map(|(_, finding)| finding)
        .collect()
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
    // A component goes where the query does not ask it of every entity.
    let fix = |part: &str| {
        let found = findings.iter().find(|f| f.message.contains(part));
        found.map_or("", |f| f.fix.as_str())
    };
    assert!(fix("world.get(..., Armor)").starts_with("Add Armor to access.read"));
    assert!(fix("world.set(..., og.Hurt)").starts_with("Add og.Hurt to access.write"));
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

/// An og function that lists reads (`#[og::reads]`) holds its caller to them, among its reads
/// or its writes.
#[test]
fn a_call_that_lists_reads_holds_its_caller_to_them() {
    let src = r#"
import { defineSystem, og } from "@origingame/engine";

export const Tally = defineSystem(
  "Tally",
  { reads: [og.Container] },
  (_q, _time, world) => {
    og.inventory.count(world, world.find("bag")!, herb);
  },
);

export const Stock = defineSystem(
  "Stock",
  { reads: [og.Container], writes: [og.ItemStack] },
  (_q, _time, world) => {
    og.inventory.count(world, world.find("bag")!, herb);
  },
);

export const Spend = defineSystem(
  "Spend",
  { reads: [og.ItemStack] },
  (_q, _time, world) => {
    must(og.inventory.remove(world, world.find("bag")!, herb, 1));
  },
);
"#;
    let findings = check_source(Path::new("src/bag.ts"), src);
    assert_eq!(
        messages(&findings),
        [
            "system 'Tally' calls og.inventory.count without og.ItemStack among its reads",
            "system 'Spend' calls og.inventory.remove without og.Container among its reads",
            "system 'Spend' calls og.inventory.remove without og.ItemStack among its writes",
        ],
    );
}

/// A helper imported from another file of the project is walked as one of the system's own
/// is, its names read as the system's file names them.
#[test]
fn a_helper_of_another_file_is_held_to_the_calling_system() {
    let runner = r#"
import { defineComponent, og, type Entity, type World } from "@origingame/engine";
export const Runner = defineComponent("Runner", {});

export function hurtRunner(world: World, runner: Entity): boolean {
  must(world.set(runner, Runner, {}));
  return must(og.combat.damage(world, { target: runner, amount: 1 }));
}
"#;
    let lava = r#"
import { defineSystem, og } from "@origingame/engine";
import { hurtRunner, Runner as Hero } from "./runner.ts";

export const LavaBurns = defineSystem(
  "LavaBurns",
  { reads: [Hero], writes: [og.Health, og.Hurt, og.Damaged, og.Died] },
  (_q, _time, world) => {
    hurtRunner(world, world.find("runner")!);
  },
);

export const Careful = defineSystem(
  "Careful",
  { writes: [Hero, og.Health, og.Hurt, og.Guard, og.Damaged, og.Parried, og.PoiseBroken, og.Died] },
  (_q, _time, world) => {
    hurtRunner(world, world.find("runner")!);
  },
);
"#;
    let findings = check_sources(
        Path::new("game"),
        &[
            (Path::new("game/src/lava.ts"), lava),
            (Path::new("game/src/runner.ts"), runner),
        ],
    );
    let found: Vec<(usize, &str)> = findings
        .iter()
        .map(|(file, f)| (*file, f.message.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (
                1,
                "system 'LavaBurns' calls world.set(..., Hero) without declaring write access (the system is in src/lava.ts)"
            ),
            (
                1,
                "system 'LavaBurns' calls og.combat.damage without og.Guard, og.Parried, og.PoiseBroken among its writes (the system is in src/lava.ts)"
            ),
        ],
    );
}

/// Every system reads the clock undeclared; none may write it, however it asks to.
#[test]
fn a_system_that_writes_the_clock_is_refused() {
    let src = r#"
export const Slow = defineSystem("Slow", { writes: [og.TimeScale, og.Time] }, (_q, time, world) => {
  must(world.resource(og.TimeScale)).scale = 0.5;
  void must(world.resource(og.Time)).tick;
});
export const Stop = defineSystem("Stop", {}, (_q, _time, world) => {
  must(world.setResource(og.Time, { tick: 0 }));
});
"#;
    let findings = check_source(Path::new("src/slow.ts"), src);
    assert_eq!(
        messages(&findings),
        [
            "system 'Slow' declares write access to og.Time, which only the engine sets",
            "system 'Stop' writes resource og.Time via world.setResource, which only the engine sets",
        ],
    );
    assert!(findings.iter().all(|f| f.fix.contains("og.TimeScale")));
}

/// `screens.request` sends an event no call names: a system that does not list it passed the
/// check and stopped the game at the first request, minutes into a run.
#[test]
fn a_system_that_asks_for_a_screen_declares_the_stacks_event() {
    let screens = r#"
import { defineScreenStack } from "@origingame/engine/ui";
export const screens = defineScreenStack({ id: "ui", state: "screen", screens: {}, initial: "title" });
export const http = { request(..._: unknown[]) {} };
"#;
    let ending = |writes: &str| {
        format!(
            r#"
import {{ defineSystem }} from "@origingame/engine";
import {{ http, screens as stack }} from "./screens.ts";
import {{ finish }} from "./finish.ts";
export const Ending = defineSystem("Ending", {{ reads: [], writes: [{writes}] }}, (_q, _t, world) => {{
  http.request(world);
  stack.request(world, "go", "results");
  finish(world);
}});
"#
        )
    };
    let finish = r#"
import { screens } from "./screens.ts";
export function finish(world: World) { screens.request(world, "go", "title"); }
"#;
    let check = |writes: &str| {
        let ending = ending(writes);
        check_sources(
            Path::new(""),
            &[
                (Path::new("src/screens.ts"), screens),
                (Path::new("src/ending.ts"), &ending),
                (Path::new("src/finish.ts"), finish),
            ],
        )
    };
    let found: Vec<(usize, u32, String)> = check("")
        .into_iter()
        .map(|(file, f)| (file, f.line, f.fix))
        .collect();
    let fix = "Add stack.Request to the writes of system 'Ending'".to_string();
    assert_eq!(found, [(1, 7, fix.clone()), (2, 3, fix)]);
    assert_eq!(check("stack.Request"), []);
}
