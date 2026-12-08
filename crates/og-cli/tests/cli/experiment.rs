use super::*;
use serde_json::{Value, json};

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
    t.value.total += row.value.damage;
  }
});

export default og.game({
  systems: [Sim],
  resources: [Tally],
  start(world) {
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
}
