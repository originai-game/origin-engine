use super::*;
use serde_json::{Value, json};

#[test]
fn experiment_replays_store_and_tracks_branch_steps() {
    let root = TempDir::new("og-experiment-store");
    std::fs::create_dir_all(root.join("src/schema")).unwrap();
    let write = |path: &str, text: &str| std::fs::write(root.join(path), text).unwrap();
    write("og-project.json", r#"{"engine":"0.1.1"}"#);
    write(
        "project.ts",
        r#"import {defineProject} from '@origingame/engine/author';
export default defineProject({name:'save', id:'save', entry:'src/main.ts', schemas:['src/schema/score.ts']});"#,
    );
    write(
        "src/schema/score.ts",
        r#"import * as s from '@origingame/engine/schema';
export const Score = s.defineResource('Score', { n:s.u32() });
export const Scored = s.defineEvent('Scored', { n:s.u32() });"#,
    );
    write(
        "src/main.ts",
        r#"import {defineSystem, og} from '@origingame/engine';
import {Score, Scored} from './schema/score';
const sim = defineSystem('Sim', {reads:[og.PlatformAnswered], writes:[Score, Scored]}, (_q,_t,w) => {
  const score = w.resource(Score);
  if (!score.ok) return;
  for (const e of w.events(og.PlatformAnswered)) {
    const answer = og.platform.result(w, e.request);
    if (answer?.ok) {
      const data = answer.data as {value?: {n:number}};
      if (data.value) score.value.n = data.value.n;
    }
  }
  if (og.input.actionValue(w,'add')) {
    const n = ++score.value.n;
    w.emit(Scored,{n});
    og.platform.storeSet(w,{key:'level',value:{n}});
  }
});
export default og.game({systems:[sim], resources:[Score],
  start(w){
    og.platform.storeGet(w,'level');
    og.input.defineAction(w,{name:'add', bindings:[{control:'Space'}]});
  },
  facts(w){const score=w.resource(Score); return {n:score.ok ? score.value.n : 0, width:og.ui.viewport(w).width};}
});"#,
    );
    let run = |plan: &Value, ok: bool| {
        let out = og()
            .args([
                "experiment",
                "--input",
                &plan.to_string(),
                "--json",
                "--project",
            ])
            .arg(&root)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .env("OG_RENDERER", "none")
            .output()
            .unwrap();
        assert_eq!(out.status.success(), ok, "{}", text(&out));
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let mut plan = json!({
        "seeds":[7], "anchor":{"tick":3}, "maxTicks":4,
        "store":{"level":{"value":{"n":40},"revision":8}}, "track":["facts.n","Score.n"],
        "variants":[{"name":"pulse","commands":"key_down:Space;wait:0.033;key_up:Space"}, {"name":"idle"}]
    });
    let result = run(&plan, true);
    let pulse = &result["variants"][0]["seeds"][0]["evidence"];
    let idle = &result["variants"][1]["seeds"][0]["evidence"];
    // Platform request IDs outlive a world snapshot. A failed A/A must be
    // visible and the entire paired block replayed in independent children.
    assert_eq!(pulse["execution"], "from-start");
    assert_eq!(idle["execution"], pulse["execution"]);
    assert_eq!(pulse["forkFailure"]["status"], "diverged");
    assert_eq!(pulse["forkFailure"]["store"], pulse["store"]);
    assert_eq!(
        pulse["store"]["level"],
        json!({"value":{"n":42},"revision":10}),
        "{pulse}"
    );
    assert_eq!(idle["store"], plan["store"]);
    assert_eq!(idle["firstDifference"]["repro"]["store"], plan["store"]);
    assert_eq!(idle["changes"], json!([]));
    assert!(
        pulse["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["event"] == "Scored" && e["tick"] == 3)
    );
    let changes = pulse["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 4);
    assert_eq!(changes[0]["tick"], 1);
    assert_eq!(changes[0]["target"], "facts.n");
    assert_eq!(changes[0]["before"], 40);
    assert!(
        changes[0]["events"]
            .as_array()
            .unwrap()
            .contains(&json!("Scored"))
    );
    assert_eq!(changes[3]["tick"], 2);
    assert_eq!(changes[3]["target"], "Score.n");
    assert_eq!(changes[3]["after"], 42);
    plan["store"] = pulse["store"].clone();
    plan["variants"] = json!([{"name":"idle"}]);
    plan["noCheck"] = json!(true);
    plan["captureSize"] = json!([540, 960]);
    let next = run(&plan, true);
    assert_eq!(
        next["variants"][0]["seeds"][0]["numeric"]["facts.width"],
        540.0
    );
    assert_eq!(
        next["variants"][0]["seeds"][0]["evidence"]["execution"],
        "snapshot"
    );
    assert_eq!(next["variants"][0]["seeds"][0]["numeric"]["facts.n"], 42.0);
    plan["captureTicks"] = json!([0, 2]);
    let refused = run(&plan, false);
    assert_eq!(refused["variants"][0]["seeds"][0]["status"], "invalid");
    plan["captureSize"] = json!([0, 540]);
    assert!(run(&plan, false).to_string().contains("captureSize"));
    plan["captureSize"] = json!([540, 960]);
    plan["captureTicks"] = json!([5]);
    assert!(run(&plan, false).to_string().contains("captureTicks"));
}

/// Headless multi-seed × multi-variant `og experiment` runs deterministic variants
/// in parallel, applies `tablePatches` via probe before ticking, and aggregates
/// distinct per-variant statistics.
#[test]
fn headless_experiment_sweeps_table_variants_across_seeds() {
    let root = TempDir::new("og-experiment-sweep");
    let write = |file: &str, content: &str| {
        let p = root.join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    };
    write("og-project.json", r#"{"engine":"0.1.1"}"#);
    write(
        "project.ts",
        r#"import { defineProject } from '@origingame/engine/author';
export default defineProject({
  name: 'exp',
  id: 'exp',
  entry: 'src/main.ts',
  schemas: ['src/schema/records.ts'],
});
"#,
    );
    write(
        "src/schema/records.ts",
        r#"import * as s from '@origingame/engine/schema';
export const Balance = s.defineComponent('Balance', { damage: s.f32() });
export const Tally = s.defineResource('Tally', { total: s.f32() });
"#,
    );
    write(
        "content/tables/weapons.ts",
        r#"import { file } from '@origingame/engine/author';
export default file.table({
  record: 'Balance',
  rows: [{ id: 'sword', values: { damage: 10 } }],
});
"#,
    );
    write(
        "src/main.ts",
        r#"import { defineSystem, og } from '@origingame/engine';
import { Balance, Tally } from './schema/records';

const Sim = defineSystem('Sim', { reads: [], writes: [Tally] }, (_q, _t, world) => {
  const t = world.resource(Tally);
  if (!t.ok) return;
  const h = og.table.row(world, 'base/tables/weapons', 'sword');
  if (!h.ok) return;
  const row = og.table.get(world, h.value, Balance);
  if (row.ok) {
    t.value.total += row.value.damage + og.input.actionValue(world, 'bonus');
  }
});

export default og.game({
  systems: [Sim],
  resources: [Tally],
  start(world) {
    const bonus = og.input.defineAction(world, { name: 'bonus', bindings: [{ control: 'Space' }] });
    if (!bonus.ok) throw new Error(bonus.reason);
    const loaded = og.table.load(world, 'base/tables/weapons', Balance);
    if (!loaded.ok) throw new Error(loaded.reason);
  },
  facts(world) {
    const t = world.resource(Tally);
    return { total: t.ok ? t.value.total : 0 };
  },
});
"#,
    );

    let req = json!({
        "seeds": [1, 2],
        "variants": [
            { "name": "baseline", "tablePatches": [] },
            {
                "name": "buffed",
                "tablePatches": [
                    { "table": "base/tables/weapons", "row": "sword", "values": { "damage": 25 } }
                ]
            }
        ],
        "reads": ["Tally.total"],
        "maxTicks": 5,
        "jobs": 2,
        "noCheck": false
    });

    let out = og()
        .args([
            "experiment",
            "--input",
            &req.to_string(),
            "--json",
            "--project",
        ])
        .arg(&root)
        .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
        .env("OG_RENDERER", "none")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let resp: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(resp["ok"], true, "{resp}");
    assert_eq!(resp["totalRuns"], 4, "{resp}");
    let variants = resp["variants"].as_array().unwrap();
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0]["name"], "baseline");
    assert_eq!(variants[1]["name"], "buffed");
    assert_eq!(variants[0]["succeeded"], 2);
    assert_eq!(variants[1]["succeeded"], 2);
    let base_mean = variants[0]["numeric"]["facts.total"]["mean"]
        .as_f64()
        .unwrap_or_else(|| panic!("baseline facts.total mean missing: {resp}"));
    let buffed_mean = variants[1]["numeric"]["facts.total"]["mean"]
        .as_f64()
        .unwrap_or_else(|| panic!("buffed facts.total mean missing: {resp}"));
    assert!(
        buffed_mean > base_mean,
        "buffed damage (25) must produce higher facts.total than baseline (10): base={base_mean}, buffed={buffed_mean} ({resp})"
    );
    // `reads: ["Tally.total"]` must unwrap `probe.get`'s `{ ok, value }` envelope cleanly.
    let base_read = variants[0]["numeric"]["Tally.total"]["mean"]
        .as_f64()
        .unwrap_or_else(|| panic!("baseline Tally.total unwrapped read missing: {resp}"));
    let buffed_read = variants[1]["numeric"]["Tally.total"]["mean"]
        .as_f64()
        .unwrap_or_else(|| panic!("buffed Tally.total unwrapped read missing: {resp}"));
    assert!(
        buffed_read > base_read,
        "buffed Tally.total ({buffed_read}) must exceed baseline ({base_read})"
    );
    assert!(
        variants[0]["booleans"].get("Tally.total.ok").is_none(),
        "probe.get envelope must not leak Tally.total.ok into booleans: {resp}"
    );
    assert_eq!((base_mean, buffed_mean), (50.0, 125.0));
    assert_eq!(variants[1]["deltas"]["facts.total"]["mean"], 75.0);

    let experiment = |plan: &Value, ok: bool| {
        let out = og()
            .args([
                "experiment",
                "--input",
                &plan.to_string(),
                "--json",
                "--project",
            ])
            .arg(&root)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap();
        assert_eq!(out.status.success(), ok, "{}", text(&out));
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let run = |plan: &Value, ok: bool| experiment(plan, ok)["variants"].take();
    let mut plan = req;
    plan["noCheck"] = json!(true);
    plan["anchor"] = json!({"tick":2});
    plan["policies"] = json!([
        {"name":"tape","inputs":[{"tick":0,"key":"Space","down":true}]},
        {"name":"react","feedback":{"target":"facts.total","below":45,"key":"Space"}},
        {"name":"late","feedback":{"target":"Tally.total","below":45,"key":"Space","delayTicks":1}},
        {"name":"miss","feedback":{"target":"facts.total","below":45,"key":"Space","missRate":1}}
    ]);
    let v = run(&plan, true);
    for (i, total) in [75., 150., 73., 146., 73., 146., 70., 145.]
        .iter()
        .enumerate()
    {
        assert_eq!(v[i]["numeric"]["facts.total"]["mean"], *total, "{}", v[i]);
        assert_eq!(
            v[i]["seeds"][0]["evidence"]["anchor"],
            v[0]["seeds"][0]["evidence"]["anchor"]
        );
    }
    assert_eq!(v[3]["paired"], 2);
    assert_eq!(v[3]["deltas"]["Tally.total"]["mean"], 73.0);
    assert_eq!(v[4]["seeds"][0]["evidence"]["inputs"][0]["tick"], 1);
    let difference = &v[3]["seeds"][0]["evidence"]["firstDifference"];
    let replay = run(&difference["repro"], true);
    assert_eq!(
        replay[0]["seeds"][0]["evidence"]["hash"],
        difference["control"]
    );
    assert_eq!(
        replay[1]["seeds"][0]["evidence"]["hash"],
        difference["candidate"]
    );
    plan["seeds"] = json!([7]);
    plan["policies"] = json!([]);
    plan["variants"][1]["tablePatches"][0]["row"] = json!("missing");
    let invalid = run(&plan, false);
    assert_eq!(invalid[1]["paired"], 0);
    assert_eq!(invalid[1]["seeds"][0]["status"], "invalid");
    assert_eq!(invalid[1]["numeric"], json!({}));
    plan["anchor"] = json!({"event":"Absent","limit":3});
    assert_eq!(run(&plan, false)[0]["seeds"][0]["status"], "unreached");
    let mut decision = json!({
        "seeds":[7], "maxTicks":3,"noCheck":true,
        "policies":[{"name":"hold","feedback":{"target":"facts.total","below":100,"key":"Space"}}],
        "variants":[{"name":"base"},{"name":"skip","decision":{"tick":1,"key":"Space","down":false}}]
    });
    let v = run(&decision, true);
    assert_eq!(v[1]["deltas"]["facts.total"]["mean"], -1.0);
    assert_eq!(v[1]["seeds"][0]["evidence"]["inputs"][2]["tick"], 2);
    decision["waitUntil"] = json!({"event":"Absent"});
    assert_eq!(run(&decision, false)[0]["seeds"][0]["status"], "censored");
    decision["waitUntil"] = Value::Null;
    decision["reads"] = json!(["Missing.value"]);
    assert_eq!(run(&decision, false)[0]["seeds"][0]["status"], "invalid");

    // An execution can succeed without the player reaching the goal. Only
    // the held key reaches 33 in three steps; dropping it loses that seed.
    let mut game = json!({
        "seeds":[7],"maxTicks":3,"noCheck":true,
        "policies":[{"name":"idle"},{"name":"hold","inputs":[{"tick":0,"key":"Space","down":true}]},
            {"name":"instrument","instrument":[{"target":"Tally.total","value":10}]}],
        "variants":[{"name":"base"},{"name":"drop","decision":{"tick":1,"key":"Space","down":false}}],
        "gameplay":{"goal":{"target":"facts.total","atLeast":33},"progress":"Tally.total",
            "risk":{"target":"facts.total","below":20,"stableTicks":2,"maxRecoveryTicks":2}}
    });
    let report = experiment(&game, true);
    let critic = &report["gameplay"];
    assert_eq!(critic["results"][0]["outcome"], "missed");
    assert_eq!(critic["results"][2]["outcome"], "met");
    assert_eq!(critic["results"][3]["lostGoalSeeds"], json!([7]));
    assert_eq!(critic["decisionTiming"][1]["ticks"]["missed"], json!([1]));
    assert_eq!(critic["comparisons"].as_array().unwrap().len(), 2);
    assert_eq!(critic["comparisons"][0]["seeds"]["right"], json!([7]));
    assert_eq!(
        report["variants"][2]["numeric"]["gameplay.longestRecoveryTicks"]["mean"],
        2.0
    );
    assert!(
        report["variants"][0]["numeric"]
            .get("gameplay.finishTicks")
            .is_none()
    );
    game["gameplay"]["progress"] = json!("facts.missing");
    let invalid = experiment(&game, false);
    assert_eq!(invalid["gameplay"]["results"][0]["outcome"], "unclear");
    assert_eq!(invalid["gameplay"]["results"][0]["observed"], 0);

    // The author-side loop freezes the observed player's delayed pulse, then
    // tests a table change with that same tape on training and holdout seeds.
    let out = Command::new("bun")
        .current_dir(repo())
        .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
        .env("CRITIC_PROJECT", &root)
        .env("CRITIC_OG", env!("CARGO_BIN_EXE_og"))
        .args(["-e", r#"
          import { nativeExperiment, decisions, runCritic } from '@origingame/engine/critic';
          const run = nativeExperiment(process.env.CRITIC_PROJECT, process.env.CRITIC_OG);
          const session = decisions();
          const scene = {maxTicks:3, gameplay:{goal:{target:'facts.total',atLeast:33},progress:'facts.total'}};
          const persona = {
            name:'delayed', intent:'collect', visible:['facts.total'], memory:1, everyTicks:3, reactionTicks:1,
            actions:[{label:'collect',key:'Space',duration:2},{label:'wait',duration:1}]
          };
          const { attempts, result } = await runCritic(run, session, {
            scene, personas:[persona], seeds:[7], holdout:[13], objective:'reach 33', budget:1,
            knobs:[{table:'base/tables/weapons',row:'sword',field:'damage',min:10,max:12,integer:true}]
          });
          console.log(JSON.stringify([attempts[0].diagnosis.issues,result.accepted.tablePatches[0].values,result.reason,result.review.evidence.map(e=>e.after.seed)]));
        "#])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        json!([["goal"], {"damage":11}, "verified", [7, 13]])
    );

    // Neither change alone reaches 35. Fixing the input boundary adds two
    // points. Raising the imported rate adds three. Leave the decoy alone.
    write("src/score.ts", "export const extra = 0, decoy = 8;\n");
    let entry = std::fs::read_to_string(root.join("src/main.ts")).unwrap();
    write(
        "src/main.ts",
        &format!(
            "import {{ extra }} from './score';\n{}",
            entry.replace(
                "+ og.input.actionValue(world, 'bonus')",
                "+ extra + (og.input.actionValue(world, 'bonus') > 1 ? 1 : 0)"
            )
        ),
    );
    write(
        "tests/score.test.ts",
        r#"
import { expect, test } from 'bun:test';
import { extra } from '../src/score';
test('the base rate stays within the per-tick cap', () => expect(extra).toBeLessThanOrEqual(1));
"#,
    );
    let out = Command::new("bun")
        .current_dir(repo())
        .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
        .env("CRITIC_PROJECT", &root)
        .env("CRITIC_OG", env!("CARGO_BIN_EXE_og"))
        .args(["-e", r#"
          import { decisions, runRepair } from '@origingame/engine/critic';
          const reviewer = decisions({provider:async ({input}) => {
            const {changes, evidence} = JSON.parse(input);
            const valid = changes.length === 2 && evidence.length === 1 && evidence[0].before.seed === 7;
            return {code:{choice: valid ? 'approve' : 'unknown'}};
          }});
          const result = await runRepair(process.env.CRITIC_PROJECT, decisions(), {
            reviewer, apply:true, budget:2, objective:'reach 35', seeds:[7], holdout:[13],
            scene:{maxTicks:3, gameplay:{goal:{target:'facts.total',atLeast:35},progress:'facts.total'}},
            personas:[{name:'delayed', intent:'collect', visible:['facts.total'], memory:1, everyTicks:3, reactionTicks:1,
              actions:[{label:'collect',key:'Space',duration:2},{label:'wait',duration:1}]}],
            discover:{files:['src/main.ts','src/score.ts'],boundaries:true,
              ranges:[{name:'extra',min:0,max:1,integer:true}]},
            memoryDirectory:process.env.CRITIC_PROJECT+'/.og/repair-history'
          }, process.env.CRITIC_OG);
          if (!result.applied) throw new Error(JSON.stringify(result));
          console.log(JSON.stringify([result.trials.map(t=>t.evidence[0].after.metrics.progress), result.review.map(p=>p.after.seed),
            result.ablations.map(a=>a.evidence[0].after.metrics.progress),result.reviews.length,
            result.routes.some(r=>r.kind==='system' && r.name==='Sim'),result.routes.some(r=>r.name==='decoy')]));
        "#])
        .output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        json!([[32, 35], [7, 13], [33, 32], 1, true, false])
    );
    assert_eq!(
        std::fs::read_to_string(root.join("src/score.ts")).unwrap(),
        "export const extra = 1, decoy = 8;\n"
    );
    assert!(
        std::fs::read_to_string(root.join("src/main.ts"))
            .unwrap()
            .contains("'bonus') >= 1")
    );
}
