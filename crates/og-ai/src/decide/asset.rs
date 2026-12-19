//! Validated native behaviour trees, machines, keys and routes. Named
//! definitions compile once; loading decodes fields and never author text.

mod cooked;
mod validate;

use og_core::glam::Vec3;
use serde::{Deserialize, Serialize};

/// A blackboard value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Num(f64),
    Bool(bool),
    Vec(#[serde(with = "cooked::vector")] Vec3),
    Entity(u64),
    Text(String),
}

impl Value {
    /// The value as a number: bools are 0 or 1, entities their handle,
    /// vectors their length, text its byte length.
    pub fn num(&self) -> f64 {
        match self {
            Value::Num(n) => *n,
            Value::Bool(b) => f64::from(u8::from(*b)),
            Value::Vec(v) => v.length() as f64,
            Value::Entity(e) => *e as f64,
            Value::Text(s) => s.len() as f64,
        }
    }
    pub fn truthy(&self) -> bool {
        match self {
            Value::Num(n) => *n != 0.0,
            Value::Bool(b) => *b,
            Value::Vec(v) => *v != Vec3::ZERO,
            Value::Entity(e) => *e != 0,
            Value::Text(s) => !s.is_empty(),
        }
    }
}

/// A comparison of a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    Is,
    Not,
    Below,
    Above,
    AtMost,
    AtLeast,
    /// No operator: the operand is truthy.
    Truthy,
}

impl Op {
    pub fn name(self) -> &'static str {
        match self {
            Op::Is => "is",
            Op::Not => "not",
            Op::Below => "below",
            Op::Above => "above",
            Op::AtMost => "atMost",
            Op::AtLeast => "atLeast",
            Op::Truthy => "",
        }
    }
    pub fn test(self, a: &Value, b: &Value) -> bool {
        let eq = match (a, b) {
            (Value::Text(x), Value::Text(y)) => x == y,
            (Value::Text(_), _) | (_, Value::Text(_)) => false,
            _ => a == b || (a.num() - b.num()).abs() < 1e-9,
        };
        match self {
            Op::Truthy => a.truthy(),
            Op::Is => eq,
            Op::Not => !eq,
            Op::Below => a.num() < b.num(),
            Op::Above => a.num() > b.num(),
            Op::AtMost => a.num() <= b.num(),
            Op::AtLeast => a.num() >= b.num(),
        }
    }
}

/// A condition: an operand (a blackboard key, `Component.field` of the
/// agent, `Resource.field`, with an optional `.x`/`.y`/`.z` lane), an
/// operator and a value: a literal, or (`against`) a key or field read
/// each time the check runs, so a threshold can live in a tuning resource.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub operand: String,
    pub op: Op,
    pub value: Value,
    /// The key, `Component.field` or `Resource.field` the operand is
    /// compared with instead of `value` (`check Foe.hp below Tuning.fleeHp`).
    pub against: Option<String>,
}

/// A speed: fixed, or read from a key or field each think (a tunable).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Speed {
    Fixed(f32),
    Read(String),
}

/// A movement or game action.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    /// To a blackboard key's point (or a fixed point); succeeds on arrival, fails when unreachable.
    MoveTo {
        key: Option<String>,
        #[serde(with = "cooked::vector")]
        point: Vec3,
        speed: Option<Speed>,
    },
    /// After a blackboard entity key's position (default `target`), slowing to a rest at reach; succeeds within reach.
    Chase {
        key: String,
        speed: Option<Speed>,
        reach: f32,
    },
    /// Away from a key's position (default `target`) until `distance` away.
    Flee {
        key: String,
        speed: Option<Speed>,
        distance: f32,
    },
    /// Round a route's points, waiting at each; `loops` false succeeds at its end.
    Patrol {
        route: usize,
        wait: f32,
        speed: Option<Speed>,
        loops: bool,
    },
    /// To random points within `radius` of where the agent started.
    Wander {
        radius: f32,
        speed: Option<Speed>,
        wait: f32,
    },
    /// Running for `seconds`, then success.
    Wait { seconds: f32 },
    /// Stops moving; success.
    Stop,
    /// Sets a blackboard key; success.
    Set { key: String, value: Value },
    /// Runs the game's command `name` with the agent's handle and `args`
    /// at the start of the next tick; success. At most once per `cooldown`.
    Command {
        name: String,
        args: Vec<String>,
        cooldown: f32,
    },
    /// A game action (`action <name> args`): running from when it starts
    /// (og.AiActionStarted) until the game ends it with og.ai.finish, then
    /// success or failure as the game said (og.AiActionStopped).
    Game { name: String, args: Vec<String> },
}

/// How a consideration's input maps onto its score: `t` is the input
/// placed between `lo` (0) and `hi` (1) and clamped to that range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Curve {
    /// `t`.
    Linear,
    /// `1 - t`.
    Inverse,
    /// `t * t`: low inputs matter little.
    Quadratic,
    /// `sqrt t`: low inputs already matter.
    Sqrt,
    /// `3t² - 2t³`: an S between the two ends.
    Smooth,
    /// 1 from `hi` on, else 0.
    Step,
}

impl Curve {
    /// The score for input `v` between `lo` and `hi` (plain f32 arithmetic and sqrt).
    pub fn score(self, v: f32, lo: f32, hi: f32) -> f32 {
        let t = if hi != lo {
            (v - lo) / (hi - lo)
        } else if v >= hi {
            1.0
        } else {
            0.0
        };
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        match self {
            Curve::Linear => t,
            Curve::Inverse => 1.0 - t,
            Curve::Quadratic => t * t,
            Curve::Sqrt => t.sqrt(),
            Curve::Smooth => t * t * (3.0 - 2.0 * t),
            Curve::Step => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

/// One factor of a utility option's score: a constant, or a key or field
/// read each think through a curve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Consideration {
    /// None: `constant`.
    pub operand: Option<String>,
    pub constant: f32,
    pub curve: Curve,
    pub lo: f32,
    pub hi: f32,
}

/// One node of a tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    /// Children in order; the first that does not fail decides (re-checked every tick).
    Selector,
    /// Children in order while they succeed (re-checked every tick from the first).
    Sequence,
    /// A sequence that resumes at its running child (earlier children are not re-checked).
    Steps,
    /// Every child every tick: `all` succeeds when all do and fails when one does; `one` the reverse.
    Parallel {
        all: bool,
    },
    Invert,
    /// Success whatever the child answers (running stays running).
    Succeed,
    /// The child `times` times (0: forever) while it succeeds.
    Repeat {
        times: u32,
    },
    /// After the child succeeds, fails for `seconds`.
    Cooldown {
        seconds: f32,
    },
    /// Fails when the child runs longer than `seconds`.
    Timeout {
        seconds: f32,
    },
    Check(Check),
    Action(Action),
    /// Another behaviour's tree, inlined from its canonical reference: its one child.
    Subtree {
        path: String,
    },
    /// Its children are options; each think the option with the highest
    /// score runs (the running one gets `inertia` more; ties to the first;
    /// none above 0 fails).
    Utility {
        inertia: f32,
    },
    /// A utility's option: its score is the product of its considerations;
    /// its children run as a sequence.
    Option {
        scores: Vec<Consideration>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub kind: Kind,
    /// The declared label, or the node kind when no label was supplied.
    pub name: String,
    pub children: Vec<usize>,
}

/// A transition of a state machine: to `to` when every check holds and the
/// state has lasted `after` seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub to: usize,
    pub checks: Vec<Check>,
    pub after: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub name: String,
    /// Instant actions on entering and leaving (`set`, `stop`, `command`).
    pub enter: Vec<Action>,
    pub exit: Vec<Action>,
    /// The node ticked while in the state (a sequence of the state's nodes), if any.
    pub body: Option<usize>,
    pub transitions: Vec<Transition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Root {
    Tree(usize),
    Machine { states: Vec<State>, initial: usize },
}

/// A compiled behaviour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Behaviour {
    pub name: String,
    /// Declared keys and their starting values, in order.
    pub keys: Vec<(String, Value)>,
    #[serde(with = "cooked::routes")]
    pub routes: Vec<(String, Vec<Vec3>)>,
    pub nodes: Vec<Node>,
    pub root: Root,
    /// The behaviours its subtree nodes inline, every one reached, in the
    /// order first met.
    pub subtrees: Vec<String>,
}

/// The keys og.ai writes every tick from the agent's perception and body.
pub const BUILTIN_KEYS: &[&str] = &[
    "self",
    "position",
    "sees",
    "heard",
    "target",
    "topThreat",
    "topThreatScore",
    "awareness",
    "targetPosition",
    "targetDistance",
    "lastSeen",
    "sinceSeen",
    "heardAt",
    "sinceHeard",
    "elapsed",
];

impl Behaviour {
    /// The canonical display name of a node path (`ReactiveFallback > ReactiveSequence chase > chase`).
    pub fn node_name(&self, i: usize) -> &str {
        self.nodes.get(i).map_or("", |n| n.name.as_str())
    }

    /// Every operand a check names (either side) that is not a key: `Component.field` or `Resource.field`.
    pub fn field_operands(&self) -> Vec<String> {
        let mut named: Vec<&String> = Vec::new();
        for n in &self.nodes {
            match &n.kind {
                Kind::Check(c) => named.extend(std::iter::once(&c.operand).chain(&c.against)),
                Kind::Option { scores } => {
                    named.extend(scores.iter().filter_map(|f| f.operand.as_ref()))
                }
                _ => {}
            }
        }
        if let Root::Machine { states, .. } = &self.root {
            for c in states
                .iter()
                .flat_map(|s| &s.transitions)
                .flat_map(|t| &t.checks)
            {
                named.extend(std::iter::once(&c.operand).chain(&c.against));
            }
        }
        let mut out: Vec<String> = Vec::new();
        for o in named {
            if !self.keys.iter().any(|k| &k.0 == o)
                && !BUILTIN_KEYS.contains(&o.as_str())
                && !o.starts_with("squad.")
                && o.contains('.')
                && !out.contains(o)
            {
                out.push(o.clone());
            }
        }
        out
    }

    /// Deterministic binary content hash (zero debug-format allocation).
    pub fn asset_hash(&self) -> u64 {
        let mut h = og_core::hash::StableHasher::new();
        let write_str = |h: &mut og_core::hash::StableHasher, s: &str| {
            h.write_u32(s.len() as u32);
            h.write(s.as_bytes());
        };
        let write_u8 = |h: &mut og_core::hash::StableHasher, b: u8| {
            h.write(&[b]);
        };
        let write_vec3 = |h: &mut og_core::hash::StableHasher, v: Vec3| {
            h.write_u32(v.x.to_bits());
            h.write_u32(v.y.to_bits());
            h.write_u32(v.z.to_bits());
        };
        let write_val = |h: &mut og_core::hash::StableHasher, v: &Value| match v {
            Value::Num(n) => {
                write_u8(h, 0);
                h.write_u64(n.to_bits());
            }
            Value::Bool(b) => {
                write_u8(h, 1);
                write_u8(h, u8::from(*b));
            }
            Value::Vec(v) => {
                write_u8(h, 2);
                write_vec3(h, *v);
            }
            Value::Entity(e) => {
                write_u8(h, 3);
                h.write_u64(*e);
            }
            Value::Text(s) => {
                write_u8(h, 4);
                write_str(h, s);
            }
        };
        let write_check = |h: &mut og_core::hash::StableHasher, c: &Check| {
            write_str(h, &c.operand);
            write_u8(h, c.op as u8);
            write_val(h, &c.value);
            match &c.against {
                Some(a) => {
                    write_u8(h, 1);
                    write_str(h, a);
                }
                None => write_u8(h, 0),
            }
        };
        let write_speed = |h: &mut og_core::hash::StableHasher, s: &Option<Speed>| match s {
            None => write_u8(h, 0),
            Some(Speed::Fixed(f)) => {
                write_u8(h, 1);
                h.write_u32(f.to_bits());
            }
            Some(Speed::Read(k)) => {
                write_u8(h, 2);
                write_str(h, k);
            }
        };
        let write_action = |h: &mut og_core::hash::StableHasher, a: &Action| match a {
            Action::MoveTo { key, point, speed } => {
                write_u8(h, 0);
                match key {
                    Some(k) => {
                        write_u8(h, 1);
                        write_str(h, k);
                    }
                    None => write_u8(h, 0),
                }
                write_vec3(h, *point);
                write_speed(h, speed);
            }
            Action::Chase { key, speed, reach } => {
                write_u8(h, 1);
                write_str(h, key);
                write_speed(h, speed);
                h.write_u32(reach.to_bits());
            }
            Action::Flee {
                key,
                speed,
                distance,
            } => {
                write_u8(h, 2);
                write_str(h, key);
                write_speed(h, speed);
                h.write_u32(distance.to_bits());
            }
            Action::Patrol {
                route,
                wait,
                speed,
                loops,
            } => {
                write_u8(h, 3);
                h.write_u32(*route as u32);
                h.write_u32(wait.to_bits());
                write_speed(h, speed);
                write_u8(h, u8::from(*loops));
            }
            Action::Wander {
                radius,
                speed,
                wait,
            } => {
                write_u8(h, 4);
                h.write_u32(radius.to_bits());
                write_speed(h, speed);
                h.write_u32(wait.to_bits());
            }
            Action::Wait { seconds } => {
                write_u8(h, 5);
                h.write_u32(seconds.to_bits());
            }
            Action::Stop => write_u8(h, 6),
            Action::Set { key, value } => {
                write_u8(h, 7);
                write_str(h, key);
                write_val(h, value);
            }
            Action::Command {
                name,
                args,
                cooldown,
            } => {
                write_u8(h, 8);
                write_str(h, name);
                h.write_u32(args.len() as u32);
                for arg in args {
                    write_str(h, arg);
                }
                h.write_u32(cooldown.to_bits());
            }
            Action::Game { name, args } => {
                write_u8(h, 9);
                write_str(h, name);
                h.write_u32(args.len() as u32);
                for arg in args {
                    write_str(h, arg);
                }
            }
        };
        write_str(&mut h, &self.name);
        h.write_u32(self.keys.len() as u32);
        for (k, v) in &self.keys {
            write_str(&mut h, k);
            write_val(&mut h, v);
        }
        h.write_u32(self.routes.len() as u32);
        for (name, pts) in &self.routes {
            write_str(&mut h, name);
            h.write_u32(pts.len() as u32);
            for &p in pts {
                write_vec3(&mut h, p);
            }
        }
        h.write_u32(self.nodes.len() as u32);
        for n in &self.nodes {
            write_str(&mut h, &n.name);
            h.write_u32(n.children.len() as u32);
            for &c in &n.children {
                h.write_u32(c as u32);
            }
            match &n.kind {
                Kind::Selector => write_u8(&mut h, 0),
                Kind::Sequence => write_u8(&mut h, 1),
                Kind::Steps => write_u8(&mut h, 2),
                Kind::Parallel { all } => {
                    write_u8(&mut h, 3);
                    write_u8(&mut h, u8::from(*all));
                }
                Kind::Invert => write_u8(&mut h, 4),
                Kind::Succeed => write_u8(&mut h, 5),
                Kind::Repeat { times } => {
                    write_u8(&mut h, 6);
                    h.write_u32(*times);
                }
                Kind::Cooldown { seconds } => {
                    write_u8(&mut h, 7);
                    h.write_u32(seconds.to_bits());
                }
                Kind::Timeout { seconds } => {
                    write_u8(&mut h, 8);
                    h.write_u32(seconds.to_bits());
                }
                Kind::Check(c) => {
                    write_u8(&mut h, 9);
                    write_check(&mut h, c);
                }
                Kind::Action(a) => {
                    write_u8(&mut h, 10);
                    write_action(&mut h, a);
                }
                Kind::Subtree { path } => {
                    write_u8(&mut h, 11);
                    write_str(&mut h, path);
                }
                Kind::Utility { inertia } => {
                    write_u8(&mut h, 12);
                    h.write_u32(inertia.to_bits());
                }
                Kind::Option { scores } => {
                    write_u8(&mut h, 13);
                    h.write_u32(scores.len() as u32);
                    for s in scores {
                        match &s.operand {
                            Some(o) => {
                                write_u8(&mut h, 1);
                                write_str(&mut h, o);
                            }
                            None => write_u8(&mut h, 0),
                        }
                        h.write_u32(s.constant.to_bits());
                        write_u8(&mut h, s.curve as u8);
                        h.write_u32(s.lo.to_bits());
                        h.write_u32(s.hi.to_bits());
                    }
                }
            }
        }
        match &self.root {
            Root::Tree(r) => {
                write_u8(&mut h, 0);
                h.write_u32(*r as u32);
            }
            Root::Machine { states, initial } => {
                write_u8(&mut h, 1);
                h.write_u32(*initial as u32);
                h.write_u32(states.len() as u32);
                for st in states {
                    write_str(&mut h, &st.name);
                    h.write_u32(st.enter.len() as u32);
                    for a in &st.enter {
                        write_action(&mut h, a);
                    }
                    h.write_u32(st.exit.len() as u32);
                    for a in &st.exit {
                        write_action(&mut h, a);
                    }
                    match st.body {
                        Some(b) => {
                            write_u8(&mut h, 1);
                            h.write_u32(b as u32);
                        }
                        None => write_u8(&mut h, 0),
                    }
                    h.write_u32(st.transitions.len() as u32);
                    for tr in &st.transitions {
                        h.write_u32(tr.to as u32);
                        h.write_u32(tr.after.to_bits());
                        h.write_u32(tr.checks.len() as u32);
                        for c in &tr.checks {
                            write_check(&mut h, c);
                        }
                    }
                }
            }
        }
        h.write_u32(self.subtrees.len() as u32);
        for s in &self.subtrees {
            write_str(&mut h, s);
        }
        h.finish()
    }
}
