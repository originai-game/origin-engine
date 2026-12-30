//! A WGSL function run by the cook: naga checks the text and this lowers its
//! tree to straight registers, each a column of [`LANES`] points, so one
//! decoded instruction does 64 points' work. Every step is IEEE-exact
//! ([`lanes`]): the same text gives the same bits on every host.
//!
//! A branch runs both sides under masks, a loop until no lane is left in it.
//! Calls are laid in place, each on the registers above its caller's.

use super::lanes::{self, floor, nearest, trunc};
use naga::valid::{Capabilities, FunctionInfo, ModuleInfo, ValidationFlags, Validator};
use naga::{
    BinaryOperator as B, Expression as E, Handle, Literal, MathFunction as M, Module, ScalarKind,
    Statement as S, TypeInner as T,
};
use std::collections::{BTreeMap, BTreeSet};

/// Points one instruction works on.
pub const LANES: usize = 64;
pub type Column = [u32; LANES];
type Reg = u32;

/// A constant's register until the program is whole and its place is known.
const CONSTANT: Reg = 1 << 31;
/// Turns a loop takes before it is called endless.
const TURNS: u32 = 1 << 14;
/// Instructions a function may lower to, its calls laid in place.
const LONGEST: usize = 400_000;

#[derive(Clone, Copy, Debug)]
enum One {
    Neg,
    Abs,
    Floor,
    Ceil,
    Round,
    Trunc,
    Sqrt,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Exp,
    Ln,
    Sign,
    NegI,
    AbsI,
    SignI,
    Not,
    FloatToInt,
    FloatToUint,
    IntToFloat,
    UintToFloat,
    IsNan,
    IsInf,
}

#[derive(Clone, Copy, Debug)]
enum Two {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Min,
    Max,
    Pow,
    Atan2,
    Eq,
    Ne,
    Lt,
    Le,
    AddI,
    SubI,
    MulI,
    DivI,
    DivU,
    RemI,
    RemU,
    MinI,
    MaxI,
    MinU,
    MaxU,
    EqI,
    NeI,
    LtI,
    LeI,
    LtU,
    LeU,
    And,
    Or,
    Xor,
    Shl,
    ShrI,
    ShrU,
}

/// The library's noises, run by the engine's own copies of them: the same
/// bits, a tenth of the time.
#[derive(Clone, Copy, Debug)]
enum Noise {
    Value3,
    Grad3,
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Noise(Noise, Reg, [Reg; 4]),
    One(One, Reg, Reg),
    Two(Two, Reg, Reg, Reg),
    /// `to = mask ? a : b`.
    Pick(Reg, Reg, Reg, Reg),
    Copy(Reg, Reg),
    /// `to = registers[base + min(offset, span - 1)]`, a lane at a time.
    Gather(Reg, Reg, Reg, u32),
    /// `registers[base + min(offset, span - 1)] = from` where the mask is set.
    Scatter(Reg, Reg, Reg, u32, Reg),
    /// Jump when no lane of the mask is set.
    Skip(Reg, usize),
    /// Jump back while a lane is set, counting turns.
    Again(Reg, usize),
}

/// A checked module, whose functions [`Source::program`] makes runnable.
pub struct Source {
    module: Module,
    info: ModuleInfo,
}

pub struct Program {
    ops: Vec<Op>,
    constants: Vec<u32>,
    registers: usize,
    inputs: usize,
    outputs: Vec<Reg>,
}

/// A program's registers, reused from one batch to the next.
pub struct Machine<'a> {
    program: &'a Program,
    registers: Vec<Column>,
}

impl Source {
    /// Parses `text` with `library` after it, so that the lines an error
    /// names are the text's own.
    pub fn new(text: &str, library: &str) -> Result<Self, String> {
        let whole = format!("{text}\n{library}");
        let lines = text.lines().count();
        let place = |at: Option<naga::SourceLocation>| {
            match at {
            Some(at) if at.line_number as usize <= lines => {
                let line = whole.lines().nth(at.line_number as usize - 1).unwrap_or("");
                format!(
                    "line {}, column {}: `{}`: ",
                    at.line_number,
                    at.line_position,
                    line.trim()
                )
            }
            // The library after it is sound: what breaks there began above.
            _ => "a brace or a parenthesis is not closed, or a function the library calls does not take what it should: ".into(),
        }
        };
        let module = naga::front::wgsl::parse_str(&whole)
            .map_err(|e| format!("{}{}", place(e.location(&whole)), e.message()))?;
        let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .map_err(|e| {
                let mut why = e.to_string();
                let mut at: &dyn std::error::Error = e.as_inner();
                while let Some(next) = at.source() {
                    why = format!("{why}: {next}");
                    at = next;
                }
                // Of the places it names, the call or the word, not the
                // function round it.
                let at = (e.spans())
                    .filter_map(|(s, _)| Some((s.to_range()?.len(), s)))
                    .min_by_key(|(len, _)| *len)
                    .map(|(_, s)| s.location(&whole));
                format!("{}{why}", place(at))
            })?;
        Ok(Self { module, info })
    }

    fn function(&self, name: &str) -> Option<Handle<naga::Function>> {
        (self.module.functions.iter())
            .find(|(_, f)| f.name.as_deref() == Some(name))
            .map(|(h, _)| h)
    }

    /// How many arguments the function `name` takes, when there is one.
    pub fn takes(&self, name: &str) -> Option<usize> {
        self.function(name)
            .map(|h| self.module.functions[h].arguments.len())
    }

    /// `name` ready to run, when it takes and gives as many numbers as the
    /// caller will hand it and read.
    pub fn program(
        &self,
        name: &str,
        wanted: &str,
        takes: &[&str],
        gives: &str,
    ) -> Result<Program, String> {
        let h = self
            .function(name)
            .ok_or_else(|| format!("there is no `{wanted}`"))?;
        let f = &self.module.functions[h];
        let same = |ty: Handle<naga::Type>, want: &str| self.type_name(ty) == want;
        let fits = f.arguments.len() == takes.len()
            && f.arguments
                .iter()
                .zip(takes)
                .all(|(a, want)| same(a.ty, want))
            && f.result.as_ref().is_some_and(|r| same(r.ty, gives));
        if !fits {
            return Err(format!("`{name}` must be `{wanted}`"));
        }
        let mut l = Lower {
            module: &self.module,
            info: &self.info,
            ops: Vec::new(),
            constants: Vec::new(),
            known: BTreeMap::new(),
            runs: BTreeMap::new(),
            top: 0,
            most: 0,
        };
        let args: Vec<Value> = (f.arguments.iter())
            .map(|a| Ok(Value::Plain(l.fresh(l.size(a.ty)?))))
            .collect::<Result<_, String>>()?;
        let inputs = l.top as usize;
        let outputs = l
            .call(h, args, None)
            .map_err(|e| format!("`{name}`: {e}"))?;
        Ok(l.finish(inputs, outputs))
    }

    fn type_name(&self, ty: Handle<naga::Type>) -> String {
        let t = &self.module.types[ty];
        match (&t.name, &t.inner) {
            (Some(n), _) => n.clone(),
            (None, T::Scalar(s)) if *s == naga::Scalar::F32 => "f32".into(),
            (None, T::Vector { size, scalar }) if *scalar == naga::Scalar::F32 => {
                format!("vec{}f", *size as u8)
            }
            _ => "?".into(),
        }
    }
}

impl Program {
    pub fn machine(&self) -> Machine<'_> {
        let mut registers = vec![[0; LANES]; self.constants.len() + self.registers];
        for (r, &c) in registers.iter_mut().zip(&self.constants) {
            *r = [c; LANES];
        }
        Machine {
            program: self,
            registers,
        }
    }
}

impl Machine<'_> {
    /// Sets input `i` of the function, its arguments' numbers in order.
    pub fn input(&mut self, i: usize, lanes: &[f32]) {
        debug_assert!(i < self.program.inputs);
        let c = &mut self.registers[self.program.constants.len() + i];
        for (to, x) in c.iter_mut().zip(lanes) {
            *to = x.to_bits();
        }
        // Lanes past the last point repeat it: they take no loop further.
        if let Some(last) = lanes.last() {
            c[lanes.len()..].fill(last.to_bits());
        }
    }

    pub fn output(&self, i: usize) -> [f32; LANES] {
        self.registers[self.program.outputs[i] as usize].map(f32::from_bits)
    }

    pub fn run(&mut self) -> Result<(), String> {
        #[cfg(target_arch = "x86_64")]
        {
            /// The same steps, eight lanes to an instruction. Without fused
            /// multiply-add, which would round otherwise.
            #[target_feature(enable = "avx2")]
            fn wide(m: &mut Machine<'_>) -> Result<(), String> {
                m.steps()
            }
            if std::arch::is_x86_feature_detected!("avx2") {
                // SAFETY: this machine has it.
                return unsafe { wide(self) };
            }
        }
        self.steps()
    }

    #[inline(always)]
    fn steps(&mut self) -> Result<(), String> {
        let r = &mut self.registers;
        let ops = &self.program.ops;
        let mut turns = 0u32;
        let mut at = 0;
        while let Some(op) = ops.get(at) {
            at += 1;
            match *op {
                Op::One(f, d, a) => {
                    let a = r[a as usize];
                    one(f, &mut r[d as usize], &a);
                }
                Op::Two(f, d, a, b) => {
                    let (a, b) = (r[a as usize], r[b as usize]);
                    two(f, &mut r[d as usize], &a, &b);
                }
                Op::Pick(d, m, a, b) => {
                    let (m, a, b) = (r[m as usize], r[a as usize], r[b as usize]);
                    let d = &mut r[d as usize];
                    for i in 0..LANES {
                        d[i] = (a[i] & m[i]) | (b[i] & !m[i]);
                    }
                }
                Op::Copy(d, a) => r[d as usize] = r[a as usize],
                Op::Noise(f, d, from) => {
                    let [x, y, z, seed] = from.map(|a| r[a as usize]);
                    let d = &mut r[d as usize];
                    match f {
                        Noise::Value3 => lanes::value3(d, [&x, &y, &z], &seed),
                        Noise::Grad3 => lanes::grad3(d, [&x, &y, &z], &seed),
                    }
                }
                Op::Gather(d, base, offset, span) => {
                    let offset = r[offset as usize];
                    let mut out = [0; LANES];
                    for i in 0..LANES {
                        out[i] = r[(base + offset[i].min(span - 1)) as usize][i];
                    }
                    r[d as usize] = out;
                }
                Op::Scatter(m, base, offset, span, from) => {
                    let (m, offset, from) = (r[m as usize], r[offset as usize], r[from as usize]);
                    for i in 0..LANES {
                        if m[i] != 0 {
                            r[(base + offset[i].min(span - 1)) as usize][i] = from[i];
                        }
                    }
                }
                Op::Skip(m, to) => {
                    if r[m as usize].iter().all(|&m| m == 0) {
                        at = to;
                    }
                }
                Op::Again(m, to) => {
                    if r[m as usize].iter().any(|&m| m != 0) {
                        turns += 1;
                        if turns > TURNS {
                            return Err(format!("a loop did not end in {TURNS} turns"));
                        }
                        at = to;
                    }
                }
            }
        }
        Ok(())
    }
}

#[inline(always)]
fn map1(d: &mut Column, a: &Column, f: impl Fn(f32) -> f32) {
    for i in 0..LANES {
        d[i] = f(f32::from_bits(a[i])).to_bits();
    }
}

#[inline(always)]
fn map2(d: &mut Column, a: &Column, b: &Column, f: impl Fn(f32, f32) -> f32) {
    for i in 0..LANES {
        d[i] = f(f32::from_bits(a[i]), f32::from_bits(b[i])).to_bits();
    }
}

#[inline(always)]
fn test(d: &mut Column, a: &Column, b: &Column, f: impl Fn(f32, f32) -> bool) {
    for i in 0..LANES {
        d[i] = u32::from(f(f32::from_bits(a[i]), f32::from_bits(b[i]))).wrapping_neg();
    }
}

#[inline(always)]
fn whole(d: &mut Column, a: &Column, b: &Column, f: impl Fn(u32, u32) -> u32) {
    for i in 0..LANES {
        d[i] = f(a[i], b[i]);
    }
}

#[inline(always)]
fn bits(d: &mut Column, a: &Column, f: impl Fn(u32) -> u32) {
    for i in 0..LANES {
        d[i] = f(a[i]);
    }
}

#[inline(always)]
fn one(f: One, d: &mut Column, a: &Column) {
    match f {
        One::Neg => map1(d, a, |x| -x),
        One::Abs => map1(d, a, f32::abs),
        One::Floor => map1(d, a, floor),
        One::Ceil => map1(d, a, |x| -floor(-x)),
        One::Round => map1(d, a, nearest),
        One::Trunc => map1(d, a, trunc),
        One::Sqrt => map1(d, a, f32::sqrt),
        One::Sin => map1(d, a, |x| lanes::sine(x, 0)),
        One::Cos => map1(d, a, |x| lanes::sine(x, 1)),
        One::Tan => map1(d, a, |x| lanes::sine(x, 0) / lanes::sine(x, 1)),
        One::Asin => map1(d, a, lanes::asin),
        One::Acos => map1(d, a, lanes::acos),
        One::Atan => map1(d, a, |x| lanes::atan2(x, 1.0)),
        One::Exp => map1(d, a, lanes::exp),
        One::Ln => map1(d, a, lanes::ln),
        One::Sign => map1(d, a, |x| {
            f32::from(u8::from(x > 0.0)) - f32::from(u8::from(x < 0.0))
        }),
        One::NegI => bits(d, a, u32::wrapping_neg),
        One::AbsI => bits(d, a, |x| (x as i32).wrapping_abs() as u32),
        One::SignI => bits(d, a, |x| (x as i32).signum() as u32),
        One::Not => bits(d, a, |x| !x),
        One::FloatToInt => bits(d, a, |x| f32::from_bits(x) as i32 as u32),
        One::FloatToUint => bits(d, a, |x| f32::from_bits(x) as u32),
        One::IntToFloat => bits(d, a, |x| (x as i32 as f32).to_bits()),
        One::UintToFloat => bits(d, a, |x| (x as f32).to_bits()),
        One::IsNan => bits(d, a, |x| {
            u32::from(f32::from_bits(x).is_nan()).wrapping_neg()
        }),
        One::IsInf => bits(d, a, |x| {
            u32::from(f32::from_bits(x).is_infinite()).wrapping_neg()
        }),
    }
}

#[inline(always)]
fn two(f: Two, d: &mut Column, a: &Column, b: &Column) {
    let int = |f: fn(i32, i32) -> i32| move |a: u32, b: u32| f(a as i32, b as i32) as u32;
    let holds = |f: fn(u32, u32) -> bool| move |a: u32, b: u32| u32::from(f(a, b)).wrapping_neg();
    match f {
        Two::Add => map2(d, a, b, |a, b| a + b),
        Two::Sub => map2(d, a, b, |a, b| a - b),
        Two::Mul => map2(d, a, b, |a, b| a * b),
        Two::Div => map2(d, a, b, |a, b| a / b),
        Two::Rem => map2(d, a, b, |a, b| a - b * trunc(a / b)),
        Two::Min => map2(d, a, b, |a, b| if b < a { b } else { a }),
        Two::Max => map2(d, a, b, |a, b| if a < b { b } else { a }),
        Two::Pow => map2(d, a, b, lanes::pow),
        Two::Atan2 => map2(d, a, b, lanes::atan2),
        Two::Eq => test(d, a, b, |a, b| a == b),
        Two::Ne => test(d, a, b, |a, b| a != b),
        Two::Lt => test(d, a, b, |a, b| a < b),
        Two::Le => test(d, a, b, |a, b| a <= b),
        Two::AddI => whole(d, a, b, u32::wrapping_add),
        Two::SubI => whole(d, a, b, u32::wrapping_sub),
        Two::MulI => whole(d, a, b, u32::wrapping_mul),
        // As WGSL has it: by zero, x / 0 is x and x % 0 is 0.
        Two::DivI => whole(
            d,
            a,
            b,
            int(|a, b| if b == 0 { a } else { a.wrapping_div(b) }),
        ),
        Two::DivU => whole(d, a, b, |a, b| a.checked_div(b).unwrap_or(a)),
        Two::RemI => whole(
            d,
            a,
            b,
            int(|a, b| if b == 0 { 0 } else { a.wrapping_rem(b) }),
        ),
        Two::RemU => whole(d, a, b, |a, b| a.checked_rem(b).unwrap_or(0)),
        Two::MinI => whole(d, a, b, int(i32::min)),
        Two::MaxI => whole(d, a, b, int(i32::max)),
        Two::MinU => whole(d, a, b, u32::min),
        Two::MaxU => whole(d, a, b, u32::max),
        Two::EqI => whole(d, a, b, holds(|a, b| a == b)),
        Two::NeI => whole(d, a, b, holds(|a, b| a != b)),
        Two::LtI => whole(d, a, b, holds(|a, b| (a as i32) < b as i32)),
        Two::LeI => whole(d, a, b, holds(|a, b| (a as i32) <= b as i32)),
        Two::LtU => whole(d, a, b, holds(|a, b| a < b)),
        Two::LeU => whole(d, a, b, holds(|a, b| a <= b)),
        Two::And => whole(d, a, b, |a, b| a & b),
        Two::Or => whole(d, a, b, |a, b| a | b),
        Two::Xor => whole(d, a, b, |a, b| a ^ b),
        Two::Shl => whole(d, a, b, |a, b| a << (b & 31)),
        Two::ShrI => whole(d, a, b, |a, b| ((a as i32) >> (b & 31)) as u32),
        Two::ShrU => whole(d, a, b, |a, b| a >> (b & 31)),
    }
}

/// Where a pointer points: registers in a row, and how far along them each
/// lane is when an index is not known before the run.
#[derive(Clone, Copy)]
struct Place {
    base: Reg,
    len: u32,
    /// The lanes' offsets, and how many registers they range over.
    offset: Option<(Reg, u32)>,
}

#[derive(Clone)]
enum Value {
    Plain(Vec<Reg>),
    Pointer(Place),
}

/// One call being laid out.
struct Frame<'a> {
    function: &'a naga::Function,
    info: &'a FunctionInfo,
    args: Vec<Value>,
    values: Vec<Option<Value>>,
    locals: BTreeMap<Handle<naga::LocalVariable>, Place>,
    /// Lanes that have not returned; none when it returns only at its end.
    live: Option<Reg>,
    result: Vec<Reg>,
    /// Each loop it is in: the lanes still in it, and still in this turn.
    loops: Vec<(Reg, Reg)>,
}

struct Lower<'a> {
    module: &'a Module,
    info: &'a ModuleInfo,
    ops: Vec<Op>,
    constants: Vec<u32>,
    known: BTreeMap<u32, Reg>,
    /// Constants in a row for an index to range over.
    runs: BTreeMap<Vec<Reg>, Reg>,
    top: Reg,
    most: Reg,
}

/// What an instruction does with a register it names.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Reads,
    Writes,
    /// The first of a row an index ranges over.
    Row(u32),
}

impl Op {
    fn each(&mut self, f: &mut dyn FnMut(&mut Reg, Use)) {
        use Use::{Reads, Row, Writes};
        match self {
            Op::One(_, d, a) | Op::Copy(d, a) => {
                f(a, Reads);
                f(d, Writes);
            }
            Op::Two(_, d, a, b) => {
                f(a, Reads);
                f(b, Reads);
                f(d, Writes);
            }
            Op::Pick(d, m, a, b) => {
                for r in [m, a, b] {
                    f(r, Reads);
                }
                f(d, Writes);
            }
            Op::Noise(_, d, from) => {
                for r in from {
                    f(r, Reads);
                }
                f(d, Writes);
            }
            Op::Gather(d, base, o, span) => {
                f(o, Reads);
                f(base, Row(*span));
                f(d, Writes);
            }
            Op::Scatter(m, base, o, span, a) => {
                for r in [m, o, a] {
                    f(r, Reads);
                }
                f(base, Row(*span));
            }
            Op::Skip(m, _) | Op::Again(m, _) => f(m, Reads),
        }
    }
}

/// `ops` without those whose result nothing reads.
fn needed(mut ops: Vec<Op>, outputs: &[Reg]) -> Vec<Op> {
    loop {
        let mut read = BTreeSet::new();
        read.extend(outputs.iter().copied());
        for op in &mut ops {
            let mut own = None;
            op.each(&mut |r, u| match u {
                Use::Writes => own = Some(*r),
                Use::Row(n) => read.extend(*r..*r + n),
                Use::Reads => {}
            });
            // What reads only itself keeps nothing alive.
            op.each(&mut |r, u| {
                if u == Use::Reads && own != Some(*r) {
                    read.insert(*r);
                }
            });
        }
        let keep: Vec<bool> = (ops.iter_mut())
            .map(|op| {
                let mut keep = true;
                op.each(&mut |r, u| {
                    if u == Use::Writes {
                        keep = read.contains(r);
                    }
                });
                keep
            })
            .collect();
        if keep.iter().all(|&k| k) {
            return ops;
        }
        let mut to = Vec::with_capacity(ops.len() + 1);
        let mut n = 0;
        for &k in &keep {
            to.push(n);
            n += usize::from(k);
        }
        to.push(n);
        let mut kept = keep.iter();
        ops.retain(|_| *kept.next().expect("one each"));
        for op in &mut ops {
            if let Op::Skip(_, t) | Op::Again(_, t) = op {
                *t = to[*t];
            }
        }
    }
}

struct Homes {
    of: Vec<Reg>,
    count: usize,
}

/// A home for each register, shared by those never alive together.
fn settle(ops: &[Op], registers: usize, inputs: usize, outputs: &[Reg]) -> Homes {
    let mut life = vec![(usize::MAX, 0usize); registers];
    let mut fixed = vec![false; registers];
    fixed[..inputs].fill(true);
    for &r in outputs.iter().filter(|&&r| r & CONSTANT == 0) {
        fixed[r as usize] = true;
    }
    let mut loops = Vec::new();
    for (at, op) in ops.iter().enumerate() {
        op.clone().each(&mut |r, u| {
            if *r & CONSTANT != 0 {
                return;
            }
            if let Use::Row(n) = u {
                fixed[*r as usize..(*r + n) as usize].fill(true);
            }
            let l = &mut life[*r as usize];
            *l = (l.0.min(at), l.1.max(at));
        });
        if let Op::Again(_, top) = op {
            loops.push((*top, at));
        }
    }
    // One alive across a loop's end or start is alive all through it. Inner
    // loops come first, as they end first.
    for (top, end) in loops {
        for l in &mut life {
            if l.0 != usize::MAX && l.0 <= end && l.1 >= top && (l.0 < top || l.1 > end) {
                *l = (l.0.min(top), l.1.max(end));
            }
        }
    }
    let mut of = vec![0; registers];
    let mut count = 0;
    for (r, _) in fixed.iter().enumerate().filter(|(_, f)| **f) {
        of[r] = count;
        count += 1;
    }
    let mut order: Vec<usize> = (0..registers)
        .filter(|&r| !fixed[r] && life[r].0 != usize::MAX)
        .collect();
    order.sort_by_key(|&r| (life[r].0, r));
    let mut busy: BTreeSet<(usize, Reg)> = BTreeSet::new();
    let mut free: BTreeSet<Reg> = BTreeSet::new();
    for r in order {
        while let Some(&(end, home)) = busy.first()
            && end < life[r].0
        {
            busy.pop_first();
            free.insert(home);
        }
        let home = free.pop_first().unwrap_or_else(|| {
            count += 1;
            count - 1
        });
        of[r] = home;
        busy.insert((life[r].1, home));
    }
    Homes {
        of,
        count: count as usize,
    }
}

impl<'a> Lower<'a> {
    /// The program with nothing in it that no output needs, on as few
    /// registers as are alive at once: they then stay in the nearest cache.
    fn finish(self, inputs: usize, outputs: Vec<Reg>) -> Program {
        let ops = needed(self.ops, &outputs);
        let homes = settle(&ops, self.most as usize, inputs, &outputs);
        let first = self.constants.len() as Reg;
        let fix = |r: Reg| {
            if r & CONSTANT == 0 {
                homes.of[r as usize] + first
            } else {
                r & !CONSTANT
            }
        };
        let mut ops = ops;
        for op in &mut ops {
            op.each(&mut |r, _| *r = fix(*r));
        }
        Program {
            ops,
            constants: self.constants,
            registers: homes.count,
            inputs,
            outputs: outputs.into_iter().map(fix).collect(),
        }
    }

    fn fresh(&mut self, n: u32) -> Vec<Reg> {
        let first = self.top;
        self.top += n;
        self.most = self.most.max(self.top);
        (first..self.top).collect()
    }

    fn reg(&mut self) -> Reg {
        self.fresh(1)[0]
    }

    fn constant(&mut self, bits: u32) -> Reg {
        *self.known.entry(bits).or_insert_with(|| {
            self.constants.push(bits);
            (self.constants.len() - 1) as Reg | CONSTANT
        })
    }

    fn float(&mut self, x: f32) -> Reg {
        self.constant(x.to_bits())
    }

    fn one(&mut self, f: One, a: Reg) -> Reg {
        let d = self.reg();
        self.ops.push(Op::One(f, d, a));
        d
    }

    fn two(&mut self, f: Two, a: Reg, b: Reg) -> Reg {
        let d = self.reg();
        self.ops.push(Op::Two(f, d, a, b));
        d
    }

    fn pick(&mut self, m: Reg, a: Reg, b: Reg) -> Reg {
        let d = self.reg();
        self.ops.push(Op::Pick(d, m, a, b));
        d
    }

    fn sum(&mut self, terms: &[Reg]) -> Reg {
        let mut s = terms[0];
        for &t in &terms[1..] {
            s = self.two(Two::Add, s, t);
        }
        s
    }

    fn dot(&mut self, a: &[Reg], b: &[Reg]) -> Reg {
        let terms: Vec<Reg> = (a.iter().zip(b))
            .map(|(&a, &b)| self.two(Two::Mul, a, b))
            .collect();
        self.sum(&terms)
    }

    fn size(&self, ty: Handle<naga::Type>) -> Result<u32, String> {
        self.inner_size(&self.module.types[ty].inner)
    }

    fn inner_size(&self, t: &T) -> Result<u32, String> {
        Ok(match t {
            T::Scalar(s) if s.width <= 4 => 1,
            T::Vector { size, .. } => *size as u32,
            T::Matrix { columns, rows, .. } => *columns as u32 * *rows as u32,
            T::Array {
                base,
                size: naga::ArraySize::Constant(n),
                ..
            } => n.get() * self.size(*base)?,
            T::Struct { members, .. } => {
                let mut n = 0;
                for m in members {
                    n += self.size(m.ty)?;
                }
                n
            }
            _ => {
                return Err("only numbers, vectors, matrices, arrays and structs work here".into());
            }
        })
    }

    /// Where part `index` of a `t` starts, its size, and how many parts it has.
    fn part(&self, t: &T, index: u32) -> Result<(u32, u32, u32), String> {
        Ok(match t {
            T::Vector { size, .. } => (index, 1, *size as u32),
            T::Matrix { columns, rows, .. } => {
                (index * *rows as u32, *rows as u32, *columns as u32)
            }
            T::Array { base, .. } => {
                let n = self.size(*base)?;
                (index * n, n, self.inner_size(t)? / n)
            }
            T::Struct { members, .. } => {
                let mut at = 0;
                for m in &members[..index as usize] {
                    at += self.size(m.ty)?;
                }
                (
                    at,
                    self.size(members[index as usize].ty)?,
                    members.len() as u32,
                )
            }
            _ => return Err("this has no parts to name".into()),
        })
    }

    /// A value from the module's own constants.
    fn global(&mut self, h: Handle<E>) -> Result<Vec<Reg>, String> {
        let module = self.module;
        let info = self.info;
        match &module.global_expressions[h] {
            E::Literal(l) => self.literal(*l).map(|r| vec![r]),
            E::Constant(c) => self.global(module.constants[*c].init),
            E::ZeroValue(ty) => {
                let zero = self.constant(0);
                Ok(vec![zero; self.size(*ty)? as usize])
            }
            E::Compose { components, .. } => {
                let mut out = Vec::new();
                for c in components {
                    out.extend(self.global(*c)?);
                }
                Ok(out)
            }
            E::Splat { size, value } => Ok(vec![self.global(*value)?[0]; *size as usize]),
            _ => {
                let _ = info;
                Err("a module constant must be a plain value here".into())
            }
        }
    }

    fn literal(&mut self, l: Literal) -> Result<Reg, String> {
        Ok(match l {
            Literal::F32(x) => self.float(x),
            Literal::U32(x) => self.constant(x),
            Literal::I32(x) => self.constant(x as u32),
            Literal::Bool(x) => self.constant(u32::from(x).wrapping_neg()),
            _ => return Err("only f32, i32, u32 and bool work here".into()),
        })
    }

    /// `regs` in a row, for an index to range over.
    fn row(&mut self, regs: &[Reg]) -> Reg {
        if regs.windows(2).all(|w| w[1] == w[0] + 1) {
            return regs[0];
        }
        if regs.iter().all(|r| r & CONSTANT != 0) {
            if let Some(&at) = self.runs.get(regs) {
                return at;
            }
            let at = self.constants.len() as Reg | CONSTANT;
            for r in regs {
                let c = self.constants[(r & !CONSTANT) as usize];
                self.constants.push(c);
            }
            self.runs.insert(regs.to_vec(), at);
            return at;
        }
        let to = self.fresh(regs.len() as u32);
        for (&d, &a) in to.iter().zip(regs) {
            self.ops.push(Op::Copy(d, a));
        }
        to[0]
    }

    fn call(
        &mut self,
        h: Handle<naga::Function>,
        args: Vec<Value>,
        mask: Option<Reg>,
    ) -> Result<Vec<Reg>, String> {
        let module: &'a Module = self.module;
        let function = &module.functions[h];
        let own = match function.name.as_deref() {
            Some("value_noise3") => Some(Noise::Value3),
            Some("grad_noise3") => Some(Noise::Grad3),
            _ => None,
        };
        if let Some(noise) = own {
            let from: Vec<Reg> = (args.into_iter())
                .flat_map(|a| match a {
                    Value::Plain(v) => v,
                    Value::Pointer(_) => Vec::new(),
                })
                .collect();
            let from = from.try_into().expect("a place and a seed");
            let d = self.reg();
            self.ops.push(Op::Noise(noise, d, from));
            return Ok(vec![d]);
        }
        let result = match &function.result {
            Some(r) => {
                let n = self.size(r.ty)?;
                self.fresh(n)
            }
            None => Vec::new(),
        };
        let floor = self.top;
        let every = self.constant(!0);
        let live = returns_early(&function.body).then(|| {
            let live = self.reg();
            self.ops.push(Op::Copy(live, mask.unwrap_or(every)));
            live
        });
        let mut f = Frame {
            function,
            info: &self.info[h],
            args,
            values: vec![None; function.expressions.len()],
            locals: BTreeMap::new(),
            live,
            result: result.clone(),
            loops: Vec::new(),
        };
        for (h, v) in function.local_variables.iter() {
            let len = self.size(v.ty)?;
            let to = self.fresh(len);
            let from = match v.init {
                Some(init) => self.plain(&mut f, init)?,
                None => vec![self.constant(0); len as usize],
            };
            for (&d, a) in to.iter().zip(from) {
                self.ops.push(Op::Copy(d, a));
            }
            f.locals.insert(
                h,
                Place {
                    base: to[0],
                    len,
                    offset: None,
                },
            );
        }
        self.block(&mut f, &function.body, mask)?;
        self.top = floor;
        Ok(result)
    }

    /// The lanes of `mask` that are still running after a statement that may
    /// have ended some.
    fn left(&mut self, f: &Frame<'_>, mask: Option<Reg>) -> Option<Reg> {
        let ends = f
            .live
            .into_iter()
            .chain(f.loops.last().into_iter().flat_map(|l| [l.0, l.1]));
        let mut m = mask;
        for e in ends {
            m = Some(match m {
                Some(m) => self.two(Two::And, m, e),
                None => e,
            });
        }
        m
    }

    fn block(
        &mut self,
        f: &mut Frame<'a>,
        block: &'a naga::Block,
        mut mask: Option<Reg>,
    ) -> Result<(), String> {
        let every = self.constant(!0);
        for (s, _) in block.span_iter() {
            if self.ops.len() > LONGEST {
                return Err(
                    "it is too long: a loop over the parts is shorter than each written out".into(),
                );
            }
            match s {
                S::Emit(range) => {
                    for h in range.clone() {
                        self.emit(f, h)?;
                    }
                }
                S::Block(b) => {
                    self.block(f, b, mask)?;
                    if diverts(b) {
                        mask = self.left(f, mask);
                    }
                }
                S::If {
                    condition,
                    accept,
                    reject,
                } => {
                    let c = self.plain(f, *condition)?[0];
                    self.branch(f, c, accept, mask)?;
                    if !reject.is_empty() {
                        let c = self.one(One::Not, c);
                        self.branch(f, c, reject, mask)?;
                    }
                    if diverts(accept) || diverts(reject) {
                        mask = self.left(f, mask);
                    }
                }
                S::Switch { selector, cases } => {
                    let x = self.plain(f, *selector)?[0];
                    // The lanes no case before took; a case that falls
                    // through leaves its own to the next.
                    let mut rest = every;
                    let mut own = self.constant(0);
                    let mut broken = Vec::new();
                    for case in cases {
                        let hit = match case.value {
                            naga::SwitchValue::I32(v) => {
                                let v = self.constant(v as u32);
                                self.two(Two::EqI, x, v)
                            }
                            naga::SwitchValue::U32(v) => {
                                let v = self.constant(v);
                                self.two(Two::EqI, x, v)
                            }
                            naga::SwitchValue::Default => {
                                // Lanes that match a case after it are not its.
                                let mut m = every;
                                for other in cases {
                                    let v = match other.value {
                                        naga::SwitchValue::I32(v) => v as u32,
                                        naga::SwitchValue::U32(v) => v,
                                        naga::SwitchValue::Default => continue,
                                    };
                                    let v = self.constant(v);
                                    let n = self.two(Two::NeI, x, v);
                                    m = self.two(Two::And, m, n);
                                }
                                m
                            }
                        };
                        own = self.two(Two::Or, own, hit);
                        if case.fall_through {
                            continue;
                        }
                        broken.push((self.two(Two::And, own, rest), &case.body));
                        let not = self.one(One::Not, own);
                        rest = self.two(Two::And, rest, not);
                        own = self.constant(0);
                    }
                    for (m, body) in broken {
                        // A `break` in it ends the case: a loop of one turn.
                        let run = self.reg();
                        let turn = self.reg();
                        let outer = f.loops.last().copied();
                        self.ops.push(Op::Copy(run, every));
                        self.ops.push(Op::Copy(turn, outer.map_or(every, |o| o.1)));
                        f.loops.push((run, turn));
                        self.branch(f, m, body, mask)?;
                        f.loops.pop();
                        if let Some(o) = outer {
                            self.ops.push(Op::Copy(o.1, turn));
                        }
                    }
                    if cases.iter().any(|c| diverts(&c.body)) {
                        mask = self.left(f, mask);
                    }
                }
                S::Loop {
                    body,
                    continuing,
                    break_if,
                } => {
                    let (run, turn) = (self.reg(), self.reg());
                    self.ops.push(Op::Copy(run, mask.unwrap_or(every)));
                    let top = self.ops.len();
                    let end = self.ops.len();
                    self.ops.push(Op::Skip(run, 0));
                    self.ops.push(Op::Copy(turn, every));
                    f.loops.push((run, turn));
                    self.block(f, body, Some(run))?;
                    let mut m = run;
                    if let Some(live) = f.live {
                        m = self.two(Two::And, run, live);
                        self.ops.push(Op::Copy(run, m));
                    }
                    self.ops.push(Op::Copy(turn, every));
                    self.block(f, continuing, Some(m))?;
                    if let Some(b) = break_if {
                        let c = self.plain(f, *b)?[0];
                        let c = self.one(One::Not, c);
                        self.ops.push(Op::Two(Two::And, run, run, c));
                    }
                    f.loops.pop();
                    self.ops.push(Op::Again(run, top));
                    self.ops[end] = Op::Skip(run, self.ops.len());
                    if diverts(body) {
                        mask = self.left(f, mask);
                    }
                }
                S::Break | S::Continue => {
                    let (run, turn) = *f.loops.last().ok_or("break outside a loop")?;
                    let to = if matches!(s, S::Break) { run } else { turn };
                    let gone = self.one(One::Not, mask.unwrap_or(every));
                    self.ops.push(Op::Two(Two::And, to, to, gone));
                    return Ok(());
                }
                S::Return { value } => {
                    if let Some(v) = value {
                        let v = self.plain(f, *v)?;
                        for (k, a) in v.into_iter().enumerate() {
                            let d = f.result[k];
                            self.ops.push(match (f.live, mask) {
                                (Some(_), Some(m)) => Op::Pick(d, m, a, d),
                                _ => Op::Copy(d, a),
                            });
                        }
                    }
                    if let Some(live) = f.live {
                        let gone = self.one(One::Not, mask.unwrap_or(every));
                        self.ops.push(Op::Two(Two::And, live, live, gone));
                    }
                    return Ok(());
                }
                S::Store { pointer, value } => {
                    let to = self.pointer(f, *pointer)?;
                    let from = self.plain(f, *value)?;
                    for (k, a) in from.into_iter().enumerate() {
                        let d = to.base + k as Reg;
                        self.ops.push(match (to.offset, mask) {
                            (Some((o, span)), m) => Op::Scatter(m.unwrap_or(every), d, o, span, a),
                            (None, Some(m)) => Op::Pick(d, m, a, d),
                            (None, None) => Op::Copy(d, a),
                        });
                    }
                }
                S::Call {
                    function,
                    arguments,
                    result,
                } => {
                    let args = (arguments.iter())
                        .map(|a| self.value(f, *a))
                        .collect::<Result<_, _>>()?;
                    let out = self.call(*function, args, mask)?;
                    if let Some(r) = result {
                        f.values[r.index()] = Some(Value::Plain(out));
                    }
                }
                _ => {
                    return Err(
                        "it may only compute: no textures, buffers, barriers or discard".into(),
                    );
                }
            }
        }
        Ok(())
    }

    fn branch(
        &mut self,
        f: &mut Frame<'a>,
        c: Reg,
        block: &'a naga::Block,
        mask: Option<Reg>,
    ) -> Result<(), String> {
        let m = match mask {
            Some(m) => self.two(Two::And, m, c),
            None => c,
        };
        let skip = self.ops.len();
        self.ops.push(Op::Skip(m, 0));
        self.block(f, block, Some(m))?;
        self.ops[skip] = Op::Skip(m, self.ops.len());
        Ok(())
    }

    fn inner(&self, f: &Frame<'a>, h: Handle<E>) -> &'a T {
        f.info[h].ty.inner_with(&self.module.types)
    }

    fn plain(&mut self, f: &mut Frame<'a>, h: Handle<E>) -> Result<Vec<Reg>, String> {
        match self.value(f, h)? {
            Value::Plain(v) => Ok(v),
            Value::Pointer(_) => Err("a pointer is no number".into()),
        }
    }

    fn pointer(&mut self, f: &mut Frame<'a>, h: Handle<E>) -> Result<Place, String> {
        match self.value(f, h)? {
            Value::Pointer(p) => Ok(p),
            Value::Plain(_) => Err("this is no variable".into()),
        }
    }

    /// The value of `h`: as emitted, or one that needs no emitting.
    fn value(&mut self, f: &mut Frame<'a>, h: Handle<E>) -> Result<Value, String> {
        if let Some(v) = &f.values[h.index()] {
            return Ok(v.clone());
        }
        self.emit(f, h)?;
        Ok(f.values[h.index()].clone().expect("emitted"))
    }

    fn emit(&mut self, f: &mut Frame<'a>, h: Handle<E>) -> Result<(), String> {
        let v = self.compute(f, h)?;
        f.values[h.index()] = Some(v);
        Ok(())
    }

    fn kind(&self, f: &Frame<'a>, h: Handle<E>) -> ScalarKind {
        match self.inner(f, h) {
            T::Scalar(s) | T::Vector { scalar: s, .. } | T::Matrix { scalar: s, .. } => s.kind,
            _ => ScalarKind::Float,
        }
    }

    fn compute(&mut self, f: &mut Frame<'a>, h: Handle<E>) -> Result<Value, String> {
        let function = f.function;
        let module = self.module;
        Ok(Value::Plain(match &function.expressions[h] {
            E::Literal(l) => vec![self.literal(*l)?],
            E::Constant(c) => self.global(module.constants[*c].init)?,
            E::ZeroValue(ty) => vec![self.constant(0); self.size(*ty)? as usize],
            E::Compose { components, .. } => {
                let mut out = Vec::new();
                for c in components {
                    out.extend(self.plain(f, *c)?);
                }
                out
            }
            E::Splat { size, value } => vec![self.plain(f, *value)?[0]; *size as usize],
            E::Swizzle {
                size,
                vector,
                pattern,
            } => {
                let v = self.plain(f, *vector)?;
                (pattern[..*size as usize].iter())
                    .map(|c| v[*c as usize])
                    .collect()
            }
            E::FunctionArgument(i) => return Ok(f.args[*i as usize].clone()),
            E::LocalVariable(v) => return Ok(Value::Pointer(f.locals[v])),
            E::Load { pointer } => {
                let p = self.pointer(f, *pointer)?;
                let to = self.fresh(p.len);
                for (k, &d) in to.iter().enumerate() {
                    let a = p.base + k as Reg;
                    self.ops.push(match p.offset {
                        Some((o, span)) => Op::Gather(d, a, o, span),
                        None => Op::Copy(d, a),
                    });
                }
                to
            }
            E::AccessIndex { base, index } => match self.value(f, *base)? {
                Value::Plain(v) => {
                    let (at, len, _) = self.part(self.inner(f, *base), *index)?;
                    v[at as usize..(at + len) as usize].to_vec()
                }
                Value::Pointer(p) => {
                    let (at, len, _) = self.part(self.pointee(f, *base)?, *index)?;
                    return Ok(Value::Pointer(Place {
                        base: p.base + at,
                        len,
                        ..p
                    }));
                }
            },
            E::Access { base, index } => {
                let i = self.plain(f, *index)?[0];
                let along = |l: &mut Self, len: u32, count: u32| {
                    let last = l.constant(count - 1);
                    let i = l.two(Two::MinU, i, last);
                    let len = l.constant(len);
                    l.two(Two::MulI, i, len)
                };
                match self.value(f, *base)? {
                    Value::Plain(v) => {
                        let (_, len, count) = self.part(self.inner(f, *base), 0)?;
                        let row = self.row(&v);
                        let o = along(self, len, count);
                        let to = self.fresh(len);
                        for (k, &d) in to.iter().enumerate() {
                            let span = len * count - k as u32;
                            self.ops.push(Op::Gather(d, row + k as Reg, o, span));
                        }
                        to
                    }
                    Value::Pointer(p) => {
                        let (_, len, count) = self.part(self.pointee(f, *base)?, 0)?;
                        let mut o = along(self, len, count);
                        let mut span = len * (count - 1) + 1;
                        if let Some((outer, s)) = p.offset {
                            o = self.two(Two::AddI, o, outer);
                            span += s - 1;
                        }
                        return Ok(Value::Pointer(Place {
                            base: p.base,
                            len,
                            offset: Some((o, span)),
                        }));
                    }
                }
            }
            E::Unary { op, expr } => {
                let kind = self.kind(f, *expr);
                let g = match (op, kind) {
                    (naga::UnaryOperator::Negate, ScalarKind::Float) => One::Neg,
                    (naga::UnaryOperator::Negate, _) => One::NegI,
                    _ => One::Not,
                };
                let v = self.plain(f, *expr)?;
                v.into_iter().map(|a| self.one(g, a)).collect()
            }
            E::Binary { op, left, right } => self.binary(f, *op, *left, *right)?,
            E::Select {
                condition,
                accept,
                reject,
            } => {
                let c = self.plain(f, *condition)?;
                let (a, b) = (self.plain(f, *accept)?, self.plain(f, *reject)?);
                (a.into_iter().zip(b).enumerate())
                    .map(|(i, (a, b))| self.pick(c[i.min(c.len() - 1)], a, b))
                    .collect()
            }
            E::Relational { fun, argument } => {
                let v = self.plain(f, *argument)?;
                use naga::RelationalFunction as R;
                match fun {
                    R::All | R::Any => {
                        let g = if matches!(fun, R::All) {
                            Two::And
                        } else {
                            Two::Or
                        };
                        let mut m = v[0];
                        for &x in &v[1..] {
                            m = self.two(g, m, x);
                        }
                        vec![m]
                    }
                    R::IsNan => v.into_iter().map(|a| self.one(One::IsNan, a)).collect(),
                    R::IsInf => v.into_iter().map(|a| self.one(One::IsInf, a)).collect(),
                }
            }
            E::Math {
                fun,
                arg,
                arg1,
                arg2,
                ..
            } => self.math(f, *fun, *arg, *arg1, *arg2)?,
            E::As { expr, target } => {
                let from = self.kind(f, *expr);
                let v = self.plain(f, *expr)?;
                v.into_iter()
                    .map(|a| self.convert(a, from, target.kind))
                    .collect()
            }
            E::Bitcast { expr, .. } => self.plain(f, *expr)?,
            E::Derivative { .. } => {
                return Err(
                    "dpdx, dpdy and fwidth need a screen; sample the function a step away instead"
                        .into(),
                );
            }
            E::GlobalVariable(_) => {
                return Err(
                    "a module's variables do not work here: pass the value, or make it a const"
                        .into(),
                );
            }
            _ => return Err("it may only compute: no textures, buffers or queries".into()),
        }))
    }

    /// The type a pointer points to.
    fn pointee(&self, f: &Frame<'a>, h: Handle<E>) -> Result<&'a T, String> {
        Ok(match self.inner(f, h) {
            T::Pointer { base, .. } => &self.module.types[*base].inner,
            _ => return Err("this is no variable".into()),
        })
    }

    fn convert(&mut self, a: Reg, from: ScalarKind, to: ScalarKind) -> Reg {
        use ScalarKind::{Bool, Float, Sint, Uint};
        let zero = self.constant(0);
        match (from, to) {
            (Float, Sint) => self.one(One::FloatToInt, a),
            (Float, Uint) => self.one(One::FloatToUint, a),
            (Float, Bool) => self.two(Two::Ne, a, zero),
            (Sint, Float) => self.one(One::IntToFloat, a),
            (Uint, Float) => self.one(One::UintToFloat, a),
            (Sint | Uint, Bool) => self.two(Two::NeI, a, zero),
            (Bool, Float) => {
                let one = self.float(1.0);
                self.two(Two::And, a, one)
            }
            (Bool, Sint | Uint) => {
                let one = self.constant(1);
                self.two(Two::And, a, one)
            }
            _ => a,
        }
    }

    fn binary(
        &mut self,
        f: &mut Frame<'a>,
        op: B,
        left: Handle<E>,
        right: Handle<E>,
    ) -> Result<Vec<Reg>, String> {
        let kind = self.kind(f, left);
        let (lt, rt) = (self.inner(f, left), self.inner(f, right));
        let (a, b) = (self.plain(f, left)?, self.plain(f, right)?);
        if op == B::Multiply {
            match (lt, rt) {
                (T::Matrix { columns, rows, .. }, T::Vector { .. }) => {
                    let (c, r) = (*columns as usize, *rows as usize);
                    return Ok((0..r)
                        .map(|i| {
                            let row: Vec<Reg> = (0..c).map(|j| a[j * r + i]).collect();
                            self.dot(&row, &b)
                        })
                        .collect());
                }
                (T::Vector { .. }, T::Matrix { rows, .. }) => {
                    return Ok(b.chunks(*rows as usize).map(|c| self.dot(&a, c)).collect());
                }
                (T::Matrix { columns, rows, .. }, T::Matrix { rows: inner, .. }) => {
                    let (c, r) = (*columns as usize, *rows as usize);
                    return Ok(b
                        .chunks(*inner as usize)
                        .flat_map(|column| (0..r).map(move |i| (column, i)))
                        .map(|(column, i)| {
                            let row: Vec<Reg> = (0..c).map(|j| a[j * r + i]).collect();
                            self.dot(&row, column)
                        })
                        .collect());
                }
                _ => {}
            }
        }
        use ScalarKind::{Float, Sint};
        let (g, swap) = match (op, kind) {
            (B::Add, Float) => (Two::Add, false),
            (B::Subtract, Float) => (Two::Sub, false),
            (B::Multiply, Float) => (Two::Mul, false),
            (B::Divide, Float) => (Two::Div, false),
            (B::Modulo, Float) => (Two::Rem, false),
            (B::Equal, Float) => (Two::Eq, false),
            (B::NotEqual, Float) => (Two::Ne, false),
            (B::Less, Float) => (Two::Lt, false),
            (B::LessEqual, Float) => (Two::Le, false),
            (B::Greater, Float) => (Two::Lt, true),
            (B::GreaterEqual, Float) => (Two::Le, true),
            (B::Add, _) => (Two::AddI, false),
            (B::Subtract, _) => (Two::SubI, false),
            (B::Multiply, _) => (Two::MulI, false),
            (B::Divide, Sint) => (Two::DivI, false),
            (B::Divide, _) => (Two::DivU, false),
            (B::Modulo, Sint) => (Two::RemI, false),
            (B::Modulo, _) => (Two::RemU, false),
            (B::Equal, _) => (Two::EqI, false),
            (B::NotEqual, _) => (Two::NeI, false),
            (B::Less, Sint) => (Two::LtI, false),
            (B::Less, _) => (Two::LtU, false),
            (B::LessEqual, Sint) => (Two::LeI, false),
            (B::LessEqual, _) => (Two::LeU, false),
            (B::Greater, Sint) => (Two::LtI, true),
            (B::Greater, _) => (Two::LtU, true),
            (B::GreaterEqual, Sint) => (Two::LeI, true),
            (B::GreaterEqual, _) => (Two::LeU, true),
            (B::And | B::LogicalAnd, _) => (Two::And, false),
            (B::InclusiveOr | B::LogicalOr, _) => (Two::Or, false),
            (B::ExclusiveOr, _) => (Two::Xor, false),
            (B::ShiftLeft, _) => (Two::Shl, false),
            (B::ShiftRight, Sint) => (Two::ShrI, false),
            (B::ShiftRight, _) => (Two::ShrU, false),
        };
        Ok((0..a.len().max(b.len()))
            .map(|i| {
                let (a, b) = (a[i.min(a.len() - 1)], b[i.min(b.len() - 1)]);
                if swap {
                    self.two(g, b, a)
                } else {
                    self.two(g, a, b)
                }
            })
            .collect())
    }

    fn length(&mut self, v: &[Reg]) -> Reg {
        if v.len() == 1 {
            return self.one(One::Abs, v[0]);
        }
        let d = self.dot(v, v);
        self.one(One::Sqrt, d)
    }

    fn math(
        &mut self,
        f: &mut Frame<'a>,
        fun: M,
        arg: Handle<E>,
        arg1: Option<Handle<E>>,
        arg2: Option<Handle<E>>,
    ) -> Result<Vec<Reg>, String> {
        let kind = self.kind(f, arg);
        let float = kind == ScalarKind::Float;
        let a = self.plain(f, arg)?;
        let b = arg1.map(|h| self.plain(f, h)).transpose()?;
        let c = arg2.map(|h| self.plain(f, h)).transpose()?;
        let b = b.unwrap_or_default();
        let c = c.unwrap_or_default();
        let n = a.len();
        let at = |v: &[Reg], i: usize| v[i.min(v.len() - 1)];
        let (min, max) = match kind {
            ScalarKind::Float => (Two::Min, Two::Max),
            ScalarKind::Sint => (Two::MinI, Two::MaxI),
            _ => (Two::MinU, Two::MaxU),
        };
        let (zero, one) = (self.float(0.0), self.float(1.0));
        let each = |l: &mut Self, g: &dyn Fn(&mut Self, usize) -> Reg| -> Vec<Reg> {
            (0..n).map(|i| g(l, i)).collect()
        };
        let simple = match fun {
            M::Abs if float => Some(One::Abs),
            M::Abs if kind == ScalarKind::Sint => Some(One::AbsI),
            M::Sign if float => Some(One::Sign),
            M::Sign => Some(One::SignI),
            M::Cos => Some(One::Cos),
            M::Sin => Some(One::Sin),
            M::Tan => Some(One::Tan),
            M::Acos => Some(One::Acos),
            M::Asin => Some(One::Asin),
            M::Atan => Some(One::Atan),
            M::Ceil => Some(One::Ceil),
            M::Floor => Some(One::Floor),
            M::Round => Some(One::Round),
            M::Trunc => Some(One::Trunc),
            M::Exp => Some(One::Exp),
            M::Log => Some(One::Ln),
            M::Sqrt => Some(One::Sqrt),
            _ => None,
        };
        if let Some(g) = simple {
            return Ok(a.into_iter().map(|a| self.one(g, a)).collect());
        }
        Ok(match fun {
            M::Abs => a,
            M::Min => each(self, &|l, i| l.two(min, a[i], at(&b, i))),
            M::Max => each(self, &|l, i| l.two(max, a[i], at(&b, i))),
            M::Clamp => each(self, &|l, i| {
                let x = l.two(max, a[i], at(&b, i));
                l.two(min, x, at(&c, i))
            }),
            M::Saturate => each(self, &|l, i| {
                let x = l.two(Two::Max, a[i], zero);
                l.two(Two::Min, x, one)
            }),
            M::Atan2 => each(self, &|l, i| l.two(Two::Atan2, a[i], at(&b, i))),
            M::Pow => each(self, &|l, i| l.two(Two::Pow, a[i], at(&b, i))),
            M::Radians | M::Degrees => {
                let k = self.float(if fun == M::Radians {
                    std::f32::consts::PI / 180.0
                } else {
                    180.0 / std::f32::consts::PI
                });
                each(self, &|l, i| l.two(Two::Mul, a[i], k))
            }
            M::Fract => each(self, &|l, i| {
                let w = l.one(One::Floor, a[i]);
                l.two(Two::Sub, a[i], w)
            }),
            M::Exp2 => {
                let two = self.float(2.0);
                each(self, &|l, i| l.two(Two::Pow, two, a[i]))
            }
            M::Log2 => {
                let k = self.float(std::f32::consts::LOG2_E);
                each(self, &|l, i| {
                    let x = l.one(One::Ln, a[i]);
                    l.two(Two::Mul, x, k)
                })
            }
            M::InverseSqrt => each(self, &|l, i| {
                let x = l.one(One::Sqrt, a[i]);
                l.two(Two::Div, one, x)
            }),
            M::Dot => {
                if !float {
                    return Err("dot of whole numbers does not work here".into());
                }
                vec![self.dot(&a, &b)]
            }
            M::Cross => [(1, 2), (2, 0), (0, 1)]
                .map(|(i, j)| {
                    let x = self.two(Two::Mul, a[i], b[j]);
                    let y = self.two(Two::Mul, a[j], b[i]);
                    self.two(Two::Sub, x, y)
                })
                .to_vec(),
            M::Length => vec![self.length(&a)],
            M::Distance => {
                let d = each(self, &|l, i| l.two(Two::Sub, a[i], b[i]));
                vec![self.length(&d)]
            }
            M::Normalize => {
                // Nothing points nowhere: a zero vector stays zero.
                let least = self.float(1e-30);
                let len = self.length(&a);
                let len = self.two(Two::Max, len, least);
                each(self, &|l, i| l.two(Two::Div, a[i], len))
            }
            M::Reflect => {
                let d = self.dot(&a, &b);
                let d = self.two(Two::Add, d, d);
                each(self, &|l, i| {
                    let x = l.two(Two::Mul, d, b[i]);
                    l.two(Two::Sub, a[i], x)
                })
            }
            M::Fma => each(self, &|l, i| {
                let x = l.two(Two::Mul, a[i], b[i]);
                l.two(Two::Add, x, c[i])
            }),
            M::Mix => each(self, &|l, i| {
                let t = at(&c, i);
                let s = l.two(Two::Sub, one, t);
                let x = l.two(Two::Mul, a[i], s);
                let y = l.two(Two::Mul, b[i], t);
                l.two(Two::Add, x, y)
            }),
            M::Step => each(self, &|l, i| {
                let m = l.two(Two::Le, a[i], b[i]);
                l.two(Two::And, m, one)
            }),
            M::SmoothStep => {
                let (three, twice) = (self.float(3.0), self.float(2.0));
                (0..c.len())
                    .map(|i| {
                        let x = self.two(Two::Sub, c[i], at(&a, i));
                        let w = self.two(Two::Sub, at(&b, i), at(&a, i));
                        let t = self.two(Two::Div, x, w);
                        let t = self.two(Two::Max, t, zero);
                        let t = self.two(Two::Min, t, one);
                        let k = self.two(Two::Mul, twice, t);
                        let k = self.two(Two::Sub, three, k);
                        let s = self.two(Two::Mul, t, t);
                        self.two(Two::Mul, s, k)
                    })
                    .collect()
            }
            M::Transpose => {
                let T::Matrix { columns, rows, .. } = self.inner(f, arg) else {
                    return Err("transpose takes a matrix".into());
                };
                let (c, r) = (*columns as usize, *rows as usize);
                (0..r)
                    .flat_map(|i| (0..c).map(move |j| (i, j)))
                    .map(|(i, j)| a[j * r + i])
                    .collect()
            }
            _ => return Err(format!("{fun:?} does not work here").to_lowercase()),
        })
    }
}

/// Whether some lanes may leave `block` before others: a return, a break or a
/// continue anywhere in it.
fn diverts(block: &naga::Block) -> bool {
    block.iter().any(|s| match s {
        S::Return { .. } | S::Break | S::Continue => true,
        S::Block(b) => diverts(b),
        S::If { accept, reject, .. } => diverts(accept) || diverts(reject),
        S::Switch { cases, .. } => cases.iter().any(|c| diverts(&c.body)),
        S::Loop { body, .. } => diverts(body),
        _ => false,
    })
}

/// Whether a function returns before its last statement.
fn returns_early(body: &naga::Block) -> bool {
    fn returns(block: &naga::Block) -> bool {
        block.iter().any(|s| match s {
            S::Return { .. } => true,
            S::Block(b) => returns(b),
            S::If { accept, reject, .. } => returns(accept) || returns(reject),
            S::Switch { cases, .. } => cases.iter().any(|c| returns(&c.body)),
            S::Loop { body, .. } => returns(body),
            _ => false,
        })
    }
    let last = body.len().saturating_sub(1);
    (body.iter().enumerate()).any(|(i, s)| match s {
        S::Return { .. } => i < last,
        S::Block(b) => returns(b),
        S::If { accept, reject, .. } => returns(accept) || returns(reject),
        S::Switch { cases, .. } => cases.iter().any(|c| returns(&c.body)),
        S::Loop { body, .. } => returns(body),
        _ => false,
    })
}
