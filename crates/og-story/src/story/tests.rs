use super::*;
use crate::asset::{Objective, Quest, Stage, Text};
use crate::bark::Ambient;
use crate::expr::Op;
use crate::yarn;

#[test]
fn settle_writes_back_rng_when_quest_condition_rolls_dice() {
    let mut lib = Library::default();
    lib.quests.insert(
        "luck".into(),
        Arc::new(Quest {
            id: "luck".into(),
            title: "Luck".into(),
            summary: String::new(),
            category: String::new(),
            giver: String::new(),
            region: String::new(),
            vars: Vec::new(),
            rewards: Vec::new(),
            stages: vec![Stage {
                id: "s1".into(),
                summary: String::new(),
                objectives: vec![Objective {
                    id: "o1".into(),
                    text: Text {
                        key: "Roll".into(),
                        args: Vec::new(),
                    },
                    target: 1,
                    when: Some(Expr::Bin(
                        Op::Lt,
                        Box::new(Expr::Invoke(
                            "dice".into(),
                            vec![Expr::Lit(Val::Num(1000.0))],
                        )),
                        Box::new(Expr::Lit(Val::Num(0.0))),
                    )),
                    optional: false,
                    hidden: false,
                    marker: None,
                    on: None,
                    filter: None,
                    line: 1,
                }],
                next: None,
                fail: None,
                line: 1,
            }],
        }),
    );
    let mut story = Story::new(Rng::new(42));
    story.start_quest(&lib, "luck").unwrap();
    let before = story.rng;
    story.settle(&lib);
    let after_first = story.rng;
    assert_ne!(before, after_first, "settle() must write back RNG advances");
    story.settle(&lib);
    assert_ne!(
        after_first, story.rng,
        "subsequent settle() calls must continue advancing RNG"
    );
}

#[test]
fn read_only_get_and_eval_never_mutate_rng_and_reject_random() {
    let d = yarn::compile(
        "#og-profile:yarn-spinner-3.2.2\n#og-name:test\ntitle: Start\n---\n<<declare $base = 10>>\n<<declare $doubled = $base * 2>>\n<<declare $roll = dice(6)>>\nHi #line:l1\n===\n",
    )
    .unwrap();
    let mut lib = Library::default();
    lib.dialogues.insert("test".into(), Arc::new(d));

    let story = Story::new(Rng::new(123));
    let rng_before = story.rng;

    // Pure smart variable evaluates cleanly without mutating story.rng.
    assert_eq!(story.get(&lib, "doubled"), Some(Val::Num(20.0)));
    assert_eq!(story.rng, rng_before);

    // Impure smart variable calling dice() is rejected by ReadOnlyScope and leaves RNG untouched.
    assert_eq!(story.get(&lib, "roll"), None);
    assert_eq!(story.rng, rng_before);

    // Direct read-only eval() also rejects random() and leaves RNG untouched.
    let expr = Expr::Invoke("random".into(), Vec::new());
    assert_eq!(story.eval(&lib, None, 0, &expr), None);
    assert_eq!(story.rng, rng_before);
}

#[test]
fn yarn3_multiple_when_headers_combine_with_and() {
    let d = yarn::compile(
        "#og-profile:yarn-spinner-3.2.2\n#og-name:dlg\ntitle: Greet\nwhen: $a\nwhen: $b\n---\n<<declare $a = false>>\n<<declare $b = false>>\nBoth true! #line:both\n===\ntitle: Greet\nwhen: always\n---\nFallback #line:fall\n===\n",
    )
    .unwrap();
    let mut lib = Library::default();
    lib.dialogues.insert("dlg".into(), Arc::new(d));

    // Only $a is true, $b is false -> must NOT match the first node (AND, not OR).
    let mut story = Story::new(Rng::new(7));
    story.set(&lib, "a", Val::Bool(true));
    story.set(&lib, "b", Val::Bool(false));
    let cid = story
        .start(&lib, "dlg", BTreeMap::new(), BTreeMap::new(), Some("Greet"))
        .unwrap();
    let shown = story.convs[&cid].history.last().unwrap();
    assert_eq!(
        shown.key, "fall",
        "multi-when headers must require ALL conditions (Op::And)"
    );

    // Both $a and $b true -> matches the first node.
    let mut story2 = Story::new(Rng::new(7));
    story2.set(&lib, "a", Val::Bool(true));
    story2.set(&lib, "b", Val::Bool(true));
    let cid2 = story2
        .start(&lib, "dlg", BTreeMap::new(), BTreeMap::new(), Some("Greet"))
        .unwrap();
    let shown2 = story2.convs[&cid2].history.last().unwrap();
    assert_eq!(shown2.key, "both");
}

#[test]
fn reset_clears_ambient_voices_and_camera() {
    let mut story = Story::new(Rng::new(99));
    story.ambient.insert(
        1,
        Ambient {
            dialogue: "d".into(),
            topic: "t".into(),
            every: 60,
            next: 10,
            jitter: 5,
        },
    );
    story.voices.insert("c1".into(), (1, 42));
    story.camera = Some((10, 20));
    story.globals.insert("flag".into(), Val::Bool(true));

    story.reset();

    assert!(story.globals.is_empty());
    assert!(story.ambient.is_empty(), "reset() must clear ambient barks");
    assert!(story.voices.is_empty(), "reset() must clear active voices");
    assert_eq!(story.camera, None, "reset() must clear camera solo state");
}
