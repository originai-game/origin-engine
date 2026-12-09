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

#[test]
fn a_line_said_shows_its_own_words_and_advance_ends_it() {
    let lib = Library::default();
    let mut story = Story::new(Rng::new(7));
    let mut cast = BTreeMap::new();
    cast.insert("smith".to_string(), 42u64);
    let conv = story
        .say_dynamic(
            0,
            Say {
                speaker: "smith".into(),
                text: "The forge is cold today.".into(),
                expression: "frown".into(),
                cast,
                ..Say::default()
            },
        )
        .unwrap();
    let c = &story.convs[&conv];
    assert!(c.is_dynamic());
    assert_eq!(c.wait, Wait::Line);
    assert_eq!(c.cast["smith"], 42);
    let first = c.history.last().unwrap().clone();
    assert_eq!(first.raw_text.as_deref(), Some("The forge is cold today."));
    assert!(first.key.is_empty());
    assert_eq!(
        story.events,
        vec![Event::Line {
            conv,
            seq: first.seq
        }]
    );

    // A second line in the same conversation is its current one.
    assert_eq!(
        story.say_dynamic(
            conv,
            Say {
                speaker: "smith".into(),
                text: "Come back tomorrow.".into(),
                ..Say::default()
            },
        ),
        Ok(conv)
    );
    let c = &story.convs[&conv];
    assert_eq!(c.history.len(), 2);
    assert!(c.history[1].seq > first.seq);

    // It has no choices, and nothing follows its line.
    assert!(story.choose(&lib, conv, 0).is_err());
    story.events.clear();
    story.advance(&lib, conv).unwrap();
    assert_eq!(story.convs[&conv].wait, Wait::Ended);
    assert_eq!(story.events, vec![Event::Ended { conv }]);
    assert!(story.advance(&lib, conv).is_err());
    let late = Say {
        text: "late".into(),
        ..Say::default()
    };
    assert!(story.say_dynamic(conv, late).is_err());
    assert!(story.say_dynamic(0, Say::default()).is_err());
}

#[test]
fn a_line_said_a_bark_said_and_a_face_survive_a_save() {
    let mut story = Story::new(Rng::new(3));
    story.tick = 10;
    let conv = story
        .say_dynamic(
            0,
            Say {
                speaker: "guard".into(),
                text: "Halt! Who goes there?".into(),
                voice: "voice/halt".into(),
                voice_ticks: 90,
                shot: "guard".into(),
                ..Say::default()
            },
        )
        .unwrap();
    story.say_bark_dynamic(9, "Nice weather.", 120).unwrap();
    story.faces.insert(9, "smile".into());
    let said = &story.barks[&9];
    assert_eq!(said.raw_text.as_deref(), Some("Nice weather."));
    assert_eq!((said.start, said.until), (10, 130));
    assert!(story.say_bark_dynamic(0, "x", 1).is_err());
    assert!(story.say_bark_dynamic(9, "", 1).is_err());

    let mut bytes = Vec::new();
    story.save(&mut bytes);
    let back = Story::load(&bytes).unwrap();
    assert_eq!(back.convs[&conv].history, story.convs[&conv].history);
    assert_eq!(back.barks, story.barks);
    assert_eq!(back.faces, story.faces);
    assert_eq!(back.events, story.events);
    let mut again = Vec::new();
    back.save(&mut again);
    assert_eq!(again, bytes, "equal state, equal bytes");
}

/// A bark said between two runs of og.story lasts its ticks from the run
/// that tells of it, so its telling finds it; one of an entity gone by
/// then is never told.
#[test]
fn a_bark_said_is_timed_from_the_run_that_tells_of_it() {
    let lib = Library::default();
    let mut story = Story::new(Rng::new(3));
    let read = |_: Option<u64>, _: &str| -> Option<crate::Val> { None };
    let alive = |e: u64| e != 5;
    story.run_barks(&lib, 10, &read, &alive);
    story.say_bark_dynamic(9, "Mind the step.", 1).unwrap();
    story.say_bark_dynamic(5, "Too late.", 1).unwrap();
    story.run_barks(&lib, 11, &read, &alive);
    assert_eq!(story.events.len(), 1, "{:?}", story.events);
    assert!(matches!(story.events[0], Event::Bark { entity: 9, .. }));
    assert_eq!((story.barks[&9].start, story.barks[&9].until), (11, 12));
    assert!(!story.barks.contains_key(&5));
    // Told (the system takes its events), it is over a tick later.
    story.events.clear();
    story.run_barks(&lib, 12, &read, &alive);
    assert!(story.barks.is_empty());
}
