//! Property-based hostile-input tests for `og-story`:
//! Arbitrary Yarn scripts, deeply nested expressions, non-finite numbers,
//! unclosed braces/tags, and random UTF-8 must never panic or hang.

use og_story::{Expr, Val, yarn};
use proptest::prelude::*;

fn hostile_yarn_source() -> impl Strategy<Value = String> {
    prop_oneof![
        // Arbitrary UTF-8 strings
        prop::collection::vec(any::<char>(), 0..256).prop_map(|v| v.into_iter().collect()),
        // Structured Yarn-like snippets with hostile expressions and deep nesting
        (
            1usize..40,
            prop_oneof![
                Just("NaN"),
                Just("Infinity"),
                Just("-Infinity"),
                Just("1e309"),
                Just("999999999999999999999999999"),
                Just("0 / 0"),
                Just("1 % 0"),
                Just("$x + $y * (1 / 0)"),
            ],
            prop::collection::vec(any::<char>(), 0..64),
        )
            .prop_map(|(depth, expr, tail)| {
                let open = "(".repeat(depth);
                let close = ")".repeat(depth);
                let tail_str: String = tail.into_iter().collect();
                format!(
                    "title: Start\n---\n<<set $a = {open}{expr}{close}>>\n<<if {expr}>>\nHello {{{open}$a{close}}} {tail_str}\n<<endif>>\n-> Choice\n===\n"
                )
            }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 256,
        ..ProptestConfig::default()
    })]

    #[test]
    fn yarn_compile_never_panics_on_arbitrary_or_hostile_input(src in hostile_yarn_source()) {
        let _ = yarn::compile(&src);
    }

    #[test]
    fn expr_eval_never_panics_on_hostile_numbers(
        a in prop_oneof![
            Just(f64::NAN),
            Just(f64::INFINITY),
            Just(f64::NEG_INFINITY),
            Just(0.0f64),
            Just(-0.0f64),
            Just(f64::MAX),
            Just(f64::MIN),
            any::<f64>(),
        ],
        b in prop_oneof![
            Just(f64::NAN),
            Just(f64::INFINITY),
            Just(f64::NEG_INFINITY),
            Just(0.0f64),
            any::<f64>(),
        ],
    ) {
        let ops = [
            og_story::expr::Op::Add,
            og_story::expr::Op::Sub,
            og_story::expr::Op::Mul,
            og_story::expr::Op::Div,
            og_story::expr::Op::Rem,
            og_story::expr::Op::Eq,
            og_story::expr::Op::Ne,
            og_story::expr::Op::Lt,
            og_story::expr::Op::Le,
            og_story::expr::Op::Gt,
            og_story::expr::Op::Ge,
        ];
        struct EmptyScope;
        impl og_story::expr::Scope for EmptyScope {
            fn var(&self, _: &str) -> Option<Val> {
                None
            }
            fn seen(&self, _: &str) -> bool {
                false
            }
            fn quest_status(&self, _: &str) -> &'static str {
                "none"
            }
            fn quest_stage(&self, _: &str) -> String {
                String::new()
            }
            fn quest_count(&self, _: &str, _: &str) -> f64 {
                0.0
            }
        }
        let scope = EmptyScope;
        for op in ops {
            let expr = Expr::Bin(op, Box::new(Expr::Lit(Val::Num(a))), Box::new(Expr::Lit(Val::Num(b))));
            let _ = expr.eval(&scope);
        }
    }
}
