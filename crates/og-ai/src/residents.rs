//! The people of a town: who lives and works where, and what each does at
//! an hour of the day. A person follows a timetable from spot to spot,
//! takes shelter from rain, runs from danger, and talks to whoever stands
//! beside them.
//!
//! A [`Person`] is all a person's state, and a step reads nothing else but
//! the town, the hour and the dangers, so a world that keeps its people
//! keeps its town. People are stepped in the order given: of two who want
//! the last seat, the first has it. Who walks them there is not here:
//! a step says where each wants to be ([`Person::goal`]).

use crate::traffic::drive::REACHED;
use og_core::glam::{Vec2, Vec3};
use og_core::hash::StableHasher;
use og_core::math::{atan2, cos, sin};

/// No spot, no person, no entry.
pub const NONE: u32 = u32::MAX;
/// Millimetres of rain an hour that send the first indoors, and how much
/// more it takes for the last.
const WET: f32 = 0.3;
const SOAKED: f32 = 1.2;
/// Seconds one keeps away once out of danger.
const SHAKEN: f32 = 20.0;
/// How near its place one has arrived, and how near two talk.
pub const THERE: f32 = 0.45;
const EARSHOT: f32 = 2.5;
/// How near two are who are in each other's way.
const REACH: f32 = 1.5;
/// Seconds a talk lasts and the pause after it, the least and the most.
const TALK: [f32; 2] = [8.0, 24.0];
const PAUSE: [f32; 2] = [4.0, 14.0];
/// Seconds one waits at a door nobody opens before giving up.
const PATIENCE: f32 = 10.0;
/// How much longer a way is than the straight line.
const WINDING: f32 = 1.3;
/// Hours either way that people differ from their timetable.
const SPREAD: f32 = 0.4;

/// The kinds of spot a person has of their own.
pub const HOME: &str = "home";
pub const WORK: &str = "work";

/// Where one lives, works, eats, meets.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// The caller's name for it.
    pub id: u64,
    pub kind: String,
    pub role: String,
    pub position: Vec3,
    pub yaw: f32,
    pub capacity: u32,
    pub sheltered: bool,
    /// Whether those there stand round it, facing its middle, or beside
    /// each other, facing its way.
    pub round: bool,
}

impl Spot {
    /// Where the holder of place `slot` stands, and which way they face.
    pub fn stand(&self, slot: u32) -> (Vec3, f32) {
        if self.capacity <= 1 {
            return (self.position, self.yaw);
        }
        let n = self.capacity as f32;
        if self.round {
            let turn = self.yaw + std::f32::consts::TAU * slot as f32 / n;
            let out = Vec3::new(sin(turn), 0.0, cos(turn));
            // An arm's length to the next, and to the one across.
            let far = (n * 1.05 / std::f32::consts::TAU).max(0.65);
            return (self.position + out * far, atan2(-out.x, -out.z));
        }
        // From the middle outwards, right and left in turn.
        let step = slot.div_ceil(2) as f32 * if slot % 2 == 1 { 0.7 } else { -0.7 };
        let right = Vec3::new(-cos(self.yaw), 0.0, sin(self.yaw));
        (self.position + right * step, self.yaw)
    }
}

/// From an hour of the day on, one is at a spot of a kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub hour: f32,
    pub kind: String,
    /// The share of days it happens; on the others what was before goes on.
    pub chance: f32,
}

/// The day of those who work as `role`.
#[derive(Clone, Debug, PartialEq)]
pub struct Timetable {
    pub role: String,
    /// By hour.
    pub entries: Vec<Entry>,
}

impl Timetable {
    /// A working day: out at half past seven, dinner at noon, the square or
    /// an inn in the evening for some, home by ten.
    pub fn plain() -> Self {
        let entries = [
            (7.5, WORK, 1.0),
            (12.0, "eat", 0.8),
            (13.0, WORK, 1.0),
            (17.5, HOME, 1.0),
            (18.5, "meet", 0.6),
            (20.0, "eat", 0.4),
            (21.5, HOME, 1.0),
        ];
        Self {
            role: String::new(),
            entries: (entries.into_iter())
                .map(|(hour, kind, chance)| Entry {
                    hour,
                    kind: kind.into(),
                    chance,
                })
                .collect(),
        }
    }
}

/// A town as its people know it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Town {
    pub spots: Vec<Spot>,
    /// The first of a role counts; the one without a role is everyone else's.
    pub timetables: Vec<Timetable>,
}

/// Why one is on the way to where one goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Why {
    /// The timetable.
    #[default]
    Routine = 0,
    /// Out of the rain.
    Rain = 1,
    /// Away from a danger.
    Danger = 2,
    /// The game sent them.
    Sent = 3,
}

/// What one is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Doing {
    /// Nothing: there is nowhere to go.
    #[default]
    Idle = 0,
    /// On the way.
    Going = 1,
    /// At the spot, about its business.
    There = 2,
    /// There, talking to `with`.
    Talking = 3,
    /// Standing for someone who has their attention.
    Attending = 4,
}

/// One person: who they are, where, and what they are about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub seed: u64,
    /// Their own spots ([`NONE`]: none).
    pub home: u32,
    pub work: u32,
    /// How fast they walk, m/s.
    pub speed: f32,
    /// A spot the game sends them to.
    pub sent: u32,
    /// Whom they stand and face.
    pub attending: Option<Vec3>,
    /// Whether they stand before a shut door on their way.
    pub barred: bool,
    /// The place they have walked to, as near as the floor goes: a spot may
    /// lie a little beside it.
    pub reached: Option<Vec3>,
    pub position: Vec3,
    /// The entry of the timetable they follow ([`NONE`]: none yet).
    pub entry: u32,
    pub why: Why,
    /// The spot they are at or going to, and which of its places is theirs.
    pub spot: u32,
    pub slot: u32,
    pub doing: Doing,
    /// Whom they talk to, among the people of the step.
    pub with: u32,
    /// The tick a talk, a pause or a fright is over.
    pub until: u32,
    /// Ticks they have been barred, wearing off as they walk.
    pub waited: u32,
    /// The spot they gave up on for want of a way in ([`NONE`]: none), until
    /// they set out anew.
    pub refused: u32,
    /// Where they go first, round something on the way ([`crate::traffic`]).
    pub via: Option<Vec3>,
    /// Where they want to be, and which way to face once there or attending.
    pub goal: Option<Vec3>,
    pub face: Option<f32>,
    /// How much faster than they walk.
    pub hurry: f32,
    /// What was worked out for them before.
    pub memo: Memo,
}

/// What a step worked out for a person that holds until something changes,
/// so the next need not again: the timetable's word and where their place
/// is. No state: a person without it, or with an old one, does the same. It
/// is of one town.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memo {
    agenda: Option<Agenda>,
    /// Of a spot and a place: [`Spot::stand`].
    stand: Option<(u32, u32, (Vec3, f32))>,
}

/// The entry a person follows over some hours.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Agenda {
    due: u32,
    /// From the one hour on to before the other.
    hours: [f64; 2],
    /// What of the person and the clock it was worked out by.
    by: (u64, u32, u32, u32, u32),
}

impl Person {
    /// Someone at `position`, who has not looked at the hour yet.
    pub fn new(seed: u64, home: u32, work: u32, position: Vec3) -> Self {
        Self {
            seed,
            home,
            work,
            speed: 1.35,
            sent: NONE,
            attending: None,
            barred: false,
            reached: None,
            position,
            entry: NONE,
            why: Why::Routine,
            spot: NONE,
            slot: 0,
            doing: Doing::Idle,
            with: NONE,
            until: 0,
            waited: 0,
            refused: NONE,
            via: None,
            goal: None,
            face: None,
            hurry: 1.0,
            memo: Memo::default(),
        }
    }
}

/// Something to run from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Danger {
    pub position: Vec3,
    pub radius: f32,
}

/// The hour and the weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    /// Hours since the first day's midnight.
    pub hours: f64,
    /// How many of them pass in a second.
    pub rate: f32,
    /// Millimetres an hour.
    pub rain: f32,
    pub tick: u32,
    /// Ticks a second.
    pub hz: f32,
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// A number from 0 to 1 of a person's seed and what it is for.
pub(crate) fn unit(seed: u64, what: u32, n: u32) -> f32 {
    let mut h = StableHasher::new();
    h.write_u64(seed);
    h.write_u32(what);
    h.write_u32(n);
    og_core::hash::unit24_of64(h.finish())
}

/// Entries of one day in [`Person::entry`]'s count.
const DAY: u32 = 64;

impl Town {
    fn spot(&self, i: u32) -> Option<&Spot> {
        self.spots.get(i as usize)
    }

    /// The timetable of one who works at `work`.
    fn timetable(&self, work: u32) -> Option<&Timetable> {
        let role = self.spot(work).map_or("", |s| &s.role);
        (self.timetables.iter().find(|t| t.role == role))
            .or_else(|| self.timetables.iter().find(|t| t.role.is_empty()))
    }

    /// The entry `p` follows at `now`, counted over all days ([`NONE`]:
    /// none).
    fn due(&self, p: &mut Person, now: &Now) -> u32 {
        let by = (
            p.seed,
            p.home,
            p.work,
            p.speed.to_bits(),
            now.rate.to_bits(),
        );
        match p.memo.agenda {
            Some(a) if a.by == by && a.hours[0] <= now.hours && now.hours < a.hours[1] => a.due,
            _ => {
                let (due, until) = self.agenda(p, now);
                let hours = [now.hours, until];
                p.memo.agenda = Some(Agenda { due, hours, by });
                due
            }
        }
    }

    /// The entry `p` follows at `now`, and the hour to ask again at. One
    /// sets out for work and for home early enough to be there on time, but
    /// not before half of what comes before is over: where the clock runs
    /// fast a walk takes hours.
    fn agenda(&self, p: &Person, now: &Now) -> (u32, f64) {
        let Some(table) = self.timetable(p.work) else {
            return (NONE, f64::INFINITY);
        };
        let way = match (self.spot(p.home), self.spot(p.work)) {
            (Some(a), Some(b)) => flat(a.position).distance(flat(b.position)),
            _ => 0.0,
        };
        let lead = (way * WINDING / p.speed.max(0.2) * now.rate).min(3.0);
        let own = SPREAD * (2.0 * unit(p.seed, 1, 0) - 1.0);
        let last = table.entries.last().map_or(0.0, |e| e.hour - 24.0);
        let today = (now.hours / 24.0).floor().max(0.0) as u32;
        let mut due = NONE;
        let mut latest = f64::NEG_INFINITY;
        // The days looked at are others past midnight.
        let mut until = f64::from(today + 1) * 24.0;
        // The day before too: its last entry lasts into the morning.
        for day in today.saturating_sub(1)..=today + 1 {
            for (i, e) in (0..DAY).zip(&table.entries) {
                let n = day * DAY + i;
                let before = i
                    .checked_sub(1)
                    .map_or(last, |k| table.entries[k as usize].hour);
                let early = if e.kind == WORK || e.kind == HOME {
                    lead.min((e.hour - before) / 2.0)
                } else {
                    0.0
                };
                let at = f64::from(day) * 24.0 + f64::from(e.hour + own - early);
                let next = at > now.hours && at < until;
                let last = at <= now.hours && at > latest;
                if (next || last) && unit(p.seed, 2, n) < e.chance {
                    if next {
                        until = at;
                    } else {
                        (due, latest) = (n, at);
                    }
                }
            }
        }
        (due, until)
    }

    /// The kind of spot entry `n` leads to; home before the first.
    fn kind(&self, p: &Person, n: u32) -> &str {
        (self.timetable(p.work))
            .filter(|_| n != NONE)
            .and_then(|t| t.entries.get((n % DAY) as usize))
            .map_or(HOME, |e| &e.kind)
    }
}

/// Who holds which place of each spot.
struct Places(Vec<Vec<u32>>);

impl Places {
    fn of(town: &Town, people: &[Person]) -> Self {
        let mut places = Self(vec![Vec::new(); town.spots.len()]);
        for p in people {
            if let Some(held) = places.0.get_mut(p.spot as usize) {
                held.push(p.slot);
            }
        }
        places
    }

    fn free(&self, town: &Town, spot: u32) -> bool {
        (self.0[spot as usize].len() as u32) < town.spots[spot as usize].capacity.max(1)
    }

    fn leave(&mut self, p: &Person) {
        if let Some(held) = self.0.get_mut(p.spot as usize)
            && let Some(at) = held.iter().position(|s| *s == p.slot)
        {
            held.swap_remove(at);
        }
    }

    /// The first place of `spot` nobody holds.
    fn take(&mut self, spot: u32) -> u32 {
        let held = &mut self.0[spot as usize];
        let slot = (0..).find(|s| !held.contains(s)).unwrap_or(0);
        held.push(slot);
        slot
    }
}

/// The nearest spot `fits` has, each person seeing the distances a little
/// differently, so not all go to the same one.
fn nearest(
    town: &Town,
    places: &Places,
    p: &Person,
    fits: impl Fn(&Spot) -> bool,
    more: impl Fn(&Spot) -> f32,
) -> Option<u32> {
    (0..)
        .zip(&town.spots)
        .filter(|(i, s)| fits(s) && places.free(town, *i))
        .map(|(i, s)| {
            let far = flat(s.position).distance(flat(p.position)) + 4.0;
            let own = 0.6 + 0.8 * unit(p.seed, 3 + p.entry, i);
            (i, far * own + more(s))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Where `p` goes now that it is `p.why`.
fn choose(town: &Town, places: &Places, p: &Person, dangers: &[Danger]) -> u32 {
    let known = |i: u32| town.spot(i).map(|_| i);
    let safe = |s: &Spot| {
        (dangers.iter()).all(|d| flat(d.position).distance(flat(s.position)) > d.radius * 1.2)
    };
    // Turned away at a door one goes home, and from there nowhere.
    if p.refused != NONE && (p.why != Why::Sent || p.sent == p.refused) {
        return known(p.home)
            .filter(|h| *h != p.refused)
            .filter(|h| p.why != Why::Danger || safe(&town.spots[*h as usize]))
            .unwrap_or(NONE);
    }
    // Another's bed or bench is no place to go.
    let open = |s: &Spot| s.kind != HOME && s.kind != WORK;
    let found = match p.why {
        Why::Sent => known(p.sent),
        Why::Danger => {
            let away = |s: &Spot| {
                let near = (dangers.iter())
                    .map(|d| flat(d.position).distance(flat(s.position)))
                    .fold(f32::INFINITY, f32::min);
                -0.5 * near.min(200.0)
            };
            (known(p.home).filter(|h| safe(&town.spots[*h as usize])))
                .or_else(|| nearest(town, places, p, |s| open(s) && safe(s), away))
        }
        Why::Rain | Why::Routine => {
            let wet = p.why == Why::Rain;
            let kind = town.kind(p, p.entry);
            let dry = |s: &Spot| !wet || s.sheltered;
            let own = match kind {
                HOME => known(p.home),
                WORK => known(p.work),
                _ => None,
            };
            let own = own.filter(|i| dry(&town.spots[*i as usize]));
            let any = |f: &dyn Fn(&Spot) -> bool| nearest(town, places, p, f, |_| 0.0);
            // Without work, a day about town.
            let kind = if kind == WORK { "meet" } else { kind };
            own.or_else(|| any(&|s| open(s) && s.kind == kind && dry(s)))
                .or_else(|| wet.then(|| any(&|s| open(s) && s.sheltered)).flatten())
                .or_else(|| known(p.home))
        }
    };
    found.unwrap_or(NONE)
}

/// Whether `p` minds the rain at `now` where the timetable has them.
fn minds(p: &Person, now: &Now) -> bool {
    if now.rain <= 0.0 {
        return false;
    }
    let most = WET + SOAKED * unit(p.seed, 0, 7);
    // In from it, one waits for it to stop.
    now.rain > if p.why == Why::Rain { most / 3.0 } else { most }
}

/// Every person a tick on.
pub fn step(town: &Town, people: &mut [Person], dangers: &[Danger], now: &Now) {
    for p in people.iter_mut() {
        if town.spot(p.spot).is_none() {
            p.spot = NONE;
        }
    }
    // Counted once someone sets out: most ticks nobody does.
    let mut places: Option<Places> = None;
    let after = |seconds: f32| now.tick + (seconds * now.hz) as u32;

    for i in 0..people.len() {
        let p = &mut people[i];
        let due = town.due(p, now);
        let near = (dangers.iter()).any(|d| flat(d.position).distance(flat(p.position)) < d.radius);
        let why = if near || (p.why == Why::Danger && now.tick < p.until) {
            Why::Danger
        } else if town.spot(p.sent).is_some() {
            Why::Sent
        } else if minds(p, now) {
            Why::Rain
        } else {
            Why::Routine
        };
        if near {
            p.until = after(SHAKEN);
        }
        // Set out again when the hour, the reason or the order is another.
        let moved = why == Why::Sent && p.spot != p.sent;
        p.waited = if p.barred {
            p.waited + 1
        } else {
            p.waited.saturating_sub(1)
        };
        let tired = p.waited as f32 > PATIENCE * now.hz;
        if due != p.entry || why != p.why {
            p.refused = NONE;
        } else if tired {
            p.refused = p.spot;
        }
        if tired {
            p.waited = 0;
        }
        if due != p.entry || why != p.why || moved || tired || p.doing == Doing::Idle {
            let places = places.get_or_insert_with(|| Places::of(town, people));
            let p = &mut people[i];
            places.leave(p);
            if p.why == Why::Danger && why != Why::Danger {
                p.until = 0;
            }
            (p.entry, p.why) = (due, why);
            let was = p.spot;
            p.spot = choose(town, places, p, dangers);
            if p.spot != NONE {
                // The same spot again is the same place.
                let kept = p.spot == was && !places.0[was as usize].contains(&p.slot);
                if kept {
                    places.0[was as usize].push(p.slot);
                } else {
                    p.slot = places.take(p.spot);
                }
            }
        }

        let p = &mut people[i];
        let stand = town.spot(p.spot).map(|s| match p.memo.stand {
            Some((spot, slot, stand)) if (spot, slot) == (p.spot, p.slot) => stand,
            _ => {
                let stand = s.stand(p.slot);
                p.memo.stand = Some((p.spot, p.slot, stand));
                stand
            }
        });
        p.goal = stand.map(|s| s.0);
        p.face = None;
        p.hurry = match p.why {
            Why::Danger => 2.4,
            Why::Rain => 1.5,
            _ => 1.0,
        };
        if p.why == Why::Danger && stand.is_none() {
            // Nowhere to hide: straight away from it.
            let from = (dangers.iter())
                .filter(|d| flat(d.position).distance(flat(p.position)) < d.radius * 1.2)
                .map(|d| (flat(p.position) - flat(d.position)).normalize_or(Vec2::X))
                .sum::<Vec2>();
            p.goal = (from != Vec2::ZERO).then(|| {
                let on = from.normalize_or(Vec2::X) * 12.0;
                p.position + Vec3::new(on.x, 0.0, on.y)
            });
        }
        if let Some(at) = p.attending.filter(|_| p.why != Why::Danger) {
            let to = flat(at) - flat(p.position);
            (p.goal, p.face) = (None, Some(atan2(to.x, to.y)));
            p.doing = Doing::Attending;
            continue;
        }
        let there = p.goal.is_some_and(|g| {
            let got = p.reached.is_some_and(|r| flat(r).distance(flat(g)) < 0.01);
            got || flat(g).distance(flat(p.position)) < THERE
        });
        p.doing = match (stand, there) {
            (Some((_, yaw)), true) => {
                p.face = Some(yaw);
                if p.doing == Doing::Talking {
                    Doing::Talking
                } else {
                    Doing::There
                }
            }
            _ if p.goal.is_some() => Doing::Going,
            _ => Doing::Idle,
        };
        let near = |v: Vec3| flat(v).distance(flat(p.position)) < REACHED;
        p.via = p.via.filter(|v| p.doing == Doing::Going && !near(*v));
    }
    exchange(people);
    talk(town, people, now);
}

/// Two who stand in each other's way to their places at a spot take each
/// other's.
fn exchange(people: &mut [Person]) {
    if people.iter().all(|p| p.doing != Doing::Going) {
        return;
    }
    // Those of one spot together, in their own order.
    let mut by_spot: Vec<(u32, usize)> = (people.iter().enumerate())
        .map(|(i, p)| (p.spot, i))
        .collect();
    by_spot.sort_unstable();
    for i in 0..people.len() {
        let p = people[i];
        let (Doing::Going, Some(own)) = (p.doing, p.goal) else {
            continue;
        };
        let far = |a: Vec3, b: Vec3| flat(a).distance_squared(flat(b));
        let first = by_spot.partition_point(|(spot, _)| *spot < p.spot);
        let same = by_spot[first..].iter().take_while(|(s, _)| *s == p.spot);
        let other = same.map(|(_, k)| *k).find(|&k| {
            let q = &people[k];
            k != i
                && q.why == p.why
                && far(q.position, p.position) < REACH * REACH
                && q.goal.is_some_and(|its| {
                    let kept = far(p.position, own) + far(q.position, its);
                    far(p.position, its) + far(q.position, own) + 0.1 < kept
                })
        });
        if let Some(k) = other {
            (people[i].goal, people[k].goal) = (people[k].goal, people[i].goal);
            (people[i].slot, people[k].slot) = (people[k].slot, people[i].slot);
        }
    }
}

/// Pairs off those who stand beside each other with nothing to do.
fn talk(town: &Town, people: &mut [Person], now: &Now) {
    let between = |p: &Person, [lo, hi]: [f32; 2]| {
        now.tick + ((lo + (hi - lo) * unit(p.seed, 4, now.tick)) * now.hz) as u32
    };
    for i in 0..people.len() {
        let p = people[i];
        let on = p.doing == Doing::Talking
            && now.tick < p.until
            && (people.get(p.with as usize))
                .is_some_and(|q| q.with == i as u32 && q.doing == Doing::Talking);
        if p.with != NONE && !on {
            // Over for both, whoever left.
            for k in [i, p.with as usize] {
                let Some(&q) = people.get(k) else { continue };
                if k != i && q.with != i as u32 {
                    continue;
                }
                let own = &mut people[k];
                own.with = NONE;
                if q.doing == Doing::Talking {
                    own.doing = Doing::There;
                }
                if q.why != Why::Danger {
                    own.until = between(&q, PAUSE);
                }
            }
        }
    }
    let free = |p: &Person| {
        p.doing == Doing::There
            && p.why != Why::Danger
            && now.tick >= p.until
            && town.spot(p.spot).is_some_and(|s| s.kind != HOME)
    };
    // Along one axis, so each looks only at those near on it.
    let mut idle: Vec<(f32, usize)> = (people.iter().enumerate())
        .filter(|(_, p)| free(p))
        .map(|(i, p)| (p.position.x, i))
        .collect();
    idle.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut in_turn: Vec<(usize, usize)> = (idle.iter().enumerate())
        .map(|(at, (_, i))| (*i, at))
        .collect();
    in_turn.sort_unstable();
    for (i, at) in in_turn {
        if !free(&people[i]) {
            continue;
        }
        let here = flat(people[i].position);
        let near = |(x, _): &&(f32, usize)| (x - here.x).abs() < EARSHOT * 1.01;
        let before = idle[..at].iter().rev().take_while(near);
        let other = (before.chain(idle[at + 1..].iter().take_while(near)))
            .map(|(_, k)| *k)
            .filter(|&k| k > i && free(&people[k]))
            .map(|k| (k, flat(people[k].position).distance(here)))
            .filter(|(_, d)| *d < EARSHOT)
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        if let Some((k, _)) = other {
            let until = between(&people[i], TALK);
            for (a, b) in [(i, k), (k, i)] {
                people[a].with = b as u32;
                people[a].until = until;
                people[a].doing = Doing::Talking;
            }
        }
    }
    for i in 0..people.len() {
        if people[i].doing == Doing::Talking {
            let to = flat(people[people[i].with as usize].position) - flat(people[i].position);
            people[i].face = Some(atan2(to.x, to.y));
        }
    }
}

/// `count` people for `town`, each with a bed and, while there are any, a
/// job, not far from it: where they are at `now`. Fewer when the beds run
/// out.
pub fn settle(town: &Town, count: usize, seed: u64, now: &Now) -> Vec<Person> {
    let mut beds: Vec<(f32, u32)> = (0..)
        .zip(&town.spots)
        .filter(|(_, s)| s.kind == HOME)
        .flat_map(|(i, s)| (0..s.capacity.max(1)).map(move |k| (i, k)))
        .map(|(i, k)| (unit(seed, i, k), i))
        .collect();
    beds.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut jobs: Vec<u32> = (town.spots.iter())
        .map(|s| if s.kind == WORK { s.capacity.max(1) } else { 0 })
        .collect();
    let mut people: Vec<Person> = Vec::new();
    for (n, &(_, home)) in (0..).zip(beds.iter().take(count)) {
        let own = (f64::from(unit(seed, 5, n)) * f64::from(u32::MAX)) as u64 + 1;
        let at = town.spots[home as usize].position;
        let work = (0..)
            .zip(&town.spots)
            .filter(|(i, _)| jobs[*i as usize] > 0)
            .map(|(i, s)| {
                let far = flat(s.position).distance(flat(at)) + 10.0;
                (i, far * (0.5 + unit(own, 6, i)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(NONE, |(i, _)| i);
        if let Some(left) = jobs.get_mut(work as usize) {
            *left -= 1;
        }
        let mut p = Person::new(own, home, work, at);
        p.speed = 1.2 + 0.35 * unit(own, 7, 0);
        people.push(p);
    }
    step(town, &mut people, &[], now);
    for p in &mut people {
        if let Some(goal) = p.goal {
            p.position = goal;
        }
    }
    people
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(kind: &str, x: f32, z: f32, capacity: u32) -> Spot {
        Spot {
            id: 0,
            kind: kind.into(),
            role: String::new(),
            position: Vec3::new(x, 0.0, z),
            yaw: 0.0,
            capacity,
            sheltered: kind == HOME || kind == WORK,
            round: kind == "meet",
        }
    }

    /// Ten houses along a street of 100 m, five workshops, a square in the
    /// open and an inn under a roof.
    fn town() -> Town {
        let mut spots: Vec<Spot> = (0..10)
            .map(|i| spot(HOME, 10.0 * i as f32, 0.0, 2))
            .collect();
        spots.extend((0..5).map(|i| spot(WORK, 20.0 * i as f32 + 5.0, 30.0, 3)));
        spots.push(spot("meet", 50.0, 15.0, 8));
        spots.push(spot("meet", 20.0, 15.0, 8));
        spots.push(spot("eat", 80.0, 20.0, 12));
        spots.last_mut().unwrap().sheltered = true;
        Town {
            spots,
            timetables: vec![Timetable::plain()],
        }
    }

    const HZ: f32 = 10.0;

    fn at(hours: f64, tick: u32) -> Now {
        Now {
            hours,
            rate: 0.05,
            rain: 0.0,
            tick,
            hz: HZ,
        }
    }

    /// Steps `people` and walks each straight to its goal.
    fn live(town: &Town, people: &mut [Person], dangers: &[Danger], now: &Now) {
        step(town, people, dangers, now);
        for p in people {
            let Some(goal) = p.goal.filter(|_| p.doing != Doing::Attending) else {
                continue;
            };
            let left = goal - p.position;
            let far = p.speed * p.hurry / HZ;
            p.position += left.clamp_length_max(far);
        }
    }

    fn of_kind(town: &Town, people: &[Person], kind: &str) -> usize {
        (people.iter())
            .filter(|p| town.spot(p.spot).is_some_and(|s| s.kind == kind))
            .count()
    }

    #[test]
    fn a_day_goes_from_home_to_work_to_dinner_and_home() {
        let town = town();
        let mut people = settle(&town, 20, 3, &at(4.0, 0));
        assert_eq!(people.len(), 20);
        assert_eq!(of_kind(&town, &people, HOME), 20, "asleep at four");
        // Fifteen jobs: five are about town while the others work.
        assert_eq!(people.iter().filter(|p| p.work == NONE).count(), 5);
        let mut seen = std::collections::BTreeMap::new();
        let mut talks = 0;
        // 20 hours at 0.05 an hour a second.
        for t in 0..4000u32 {
            let now = at(4.0 + f64::from(t) * 0.05 / f64::from(HZ), t);
            live(&town, &mut people, &[], &now);
            talks += people.iter().filter(|p| p.doing == Doing::Talking).count();
            for (i, s) in (0..).zip(&town.spots) {
                let mut held: Vec<u32> = (people.iter())
                    .filter(|p| p.spot == i)
                    .map(|p| p.slot)
                    .collect();
                assert!(
                    held.len() as u32 <= s.capacity,
                    "spot {i} is overfull at {t}"
                );
                held.sort_unstable();
                held.dedup();
                assert_eq!(held.len(), people.iter().filter(|p| p.spot == i).count());
            }
            if t % 200 == 0 {
                let count = |k| of_kind(&town, &people, k);
                seen.insert(4 + t / 200, (count(HOME), count(WORK), count("eat")));
            }
        }
        assert_eq!(seen[&10], (0, 15, 0), "{seen:?}");
        assert!(seen[&14].1 == 15 && seen[&23].0 == 20, "{seen:?}");
        let dined = (12..=13).map(|h| seen[&h].2).max().unwrap();
        assert!(dined >= 8, "{seen:?}");
        assert!(talks > 1000, "{talks} ticks of talk");
        let there = people.iter().filter(|p| p.doing == Doing::There).count();
        assert_eq!(there, 20, "all in at midnight");
    }

    /// Side by side before a door, each has its place where the other is:
    /// neither lets the other by.
    #[test]
    fn two_in_each_others_way_take_each_others_place() {
        let mut town = town();
        town.spots[0].capacity = 3;
        let at_four = at(4.0, 0);
        let mut people: Vec<Person> = (0..3)
            .map(|i| Person::new(i + 1, 0, NONE, Vec3::ZERO))
            .collect();
        step(&town, &mut people, &[], &at_four);
        let places: Vec<Vec3> = people.iter().map(|p| p.goal.unwrap()).collect();
        // The places in a row are 1, 0, 2. The second and the third stand on
        // each other's; then the first is at its own, before the third,
        // which comes from the second's side.
        for (stand, theirs) in [
            ([places[0], places[2], places[1]], [0, 2, 1]),
            ([places[0], places[1] * 9.0, places[1]], [2, 1, 0]),
        ] {
            let mut people = people.clone();
            for (p, at) in people.iter_mut().zip(stand) {
                p.position = at;
            }
            step(&town, &mut people, &[], &at_four);
            step(&town, &mut people, &[], &at_four);
            for (p, theirs) in people.iter().zip(theirs) {
                assert_eq!(p.goal, Some(places[theirs]), "{stand:?}");
            }
        }
    }

    #[test]
    fn rain_sends_people_under_a_roof_and_its_end_lets_them_out() {
        let town = town();
        let noon = |tick, rain| Now {
            rain,
            ..at(10.0, tick)
        };
        let mut people = settle(&town, 20, 3, &noon(0, 0.0));
        let out = |people: &[Person]| {
            (people.iter())
                .filter(|p| town.spot(p.spot).is_some_and(|s| !s.sheltered))
                .count()
        };
        assert_eq!(out(&people), 5, "those without work, on the squares");
        for t in 1..200 {
            live(&town, &mut people, &[], &noon(t, 5.0));
        }
        assert_eq!(out(&people), 0);
        assert_eq!(of_kind(&town, &people, WORK), 15, "work is under a roof");
        // A drizzle that sent none out keeps those in who are in.
        let mut dry = settle(&town, 20, 3, &noon(0, 0.0));
        live(&town, &mut dry, &[], &noon(1, 0.29));
        live(&town, &mut people, &[], &noon(200, 0.6));
        assert_eq!((out(&dry), out(&people)), (5, 0));
        live(&town, &mut people, &[], &noon(201, 0.0));
        assert_eq!(out(&people), 5);
    }

    #[test]
    fn danger_empties_the_place_and_is_forgotten() {
        let town = town();
        let mut people = settle(&town, 20, 3, &at(10.0, 0));
        let fire = Danger {
            position: Vec3::new(45.0, 0.0, 30.0),
            radius: 25.0,
        };
        let near = |people: &[Person]| {
            (people.iter())
                .filter(|p| p.position.distance(fire.position) < fire.radius)
                .count()
        };
        assert!(near(&people) >= 6);
        for t in 1..300 {
            live(&town, &mut people, &[fire], &at(10.0, t));
        }
        assert_eq!(near(&people), 0);
        // Those it never reached went on with their work.
        assert!(people.iter().any(|p| p.why == Why::Routine));
        for t in 300..1200 {
            live(&town, &mut people, &[], &at(10.0, t));
        }
        assert_eq!(of_kind(&town, &people, WORK), 15);
        assert!(people.iter().all(|p| p.why == Why::Routine));
    }

    #[test]
    fn one_spoken_to_stands_and_goes_on_after() {
        let town = town();
        let mut people = settle(&town, 20, 3, &at(10.0, 0));
        let (was, asker) = (people[4], Vec3::new(people[4].position.x + 3.0, 0.0, 0.0));
        people[4].attending = Some(asker);
        // Past noon: the others go to dinner.
        live(&town, &mut people, &[], &at(12.9, 1));
        let p = people[4];
        assert_eq!(
            (p.doing, p.goal, p.position),
            (Doing::Attending, None, was.position)
        );
        assert!(p.face.unwrap() > 0.0, "towards +x");
        people[4].attending = None;
        live(&town, &mut people, &[], &at(12.9, 2));
        assert_ne!(people[4].doing, Doing::Attending);
        // The game sends one, and lets go of them.
        people[4].sent = 16;
        live(&town, &mut people, &[], &at(12.9, 3));
        assert_eq!((people[4].spot, people[4].why), (16, Why::Sent));
        people[4].sent = NONE;
        live(&town, &mut people, &[], &at(12.9, 4));
        assert_eq!(people[4].why, Why::Routine);
    }

    /// Barred at work one goes home, barred there too one stands, and the
    /// next hour one tries again. A door that opens in time is waited for.
    #[test]
    fn one_gives_up_at_a_door_nobody_opens() {
        let town = town();
        let mut people = settle(&town, 1, 3, &at(4.0, 0));
        let (home, work) = (people[0].home, people[0].work);
        let mut tick = 0;
        let mut wait = |people: &mut [Person], hours: f64, seconds: f32, barred: bool| {
            for _ in 0..(seconds * HZ) as u32 {
                tick += 1;
                people[0].barred = barred;
                step(&town, people, &[], &at(hours, tick));
            }
            people[0].spot
        };
        assert_eq!(wait(&mut people, 9.5, 1.0, false), work);
        assert_eq!(wait(&mut people, 9.5, 9.0, true), work);
        assert_eq!(wait(&mut people, 9.5, 9.0, false), work);
        assert_eq!(wait(&mut people, 9.5, 11.0, true), home);
        assert_eq!(
            wait(&mut people, 9.5, 60.0, false),
            home,
            "not back at once"
        );
        assert_eq!(wait(&mut people, 9.5, 11.0, true), NONE);
        assert_eq!((people[0].doing, people[0].goal), (Doing::Idle, None));
        assert_eq!(wait(&mut people, 9.5, 60.0, false), NONE);
        // Sent somewhere else they go.
        people[0].sent = 15;
        assert_eq!(wait(&mut people, 9.5, 1.0, false), 15);
        assert_eq!(wait(&mut people, 9.5, 11.0, true), home);
        people[0].sent = 16;
        assert_eq!(wait(&mut people, 9.5, 1.0, false), 16);
        people[0].sent = NONE;
        assert_eq!(wait(&mut people, 15.0, 1.0, false), work);
    }

    /// A place beside the floor is reached where the floor ends, and only
    /// by who walked to that one.
    #[test]
    fn a_place_beside_the_floor_is_reached_from_its_edge() {
        let town = town();
        let mut people = settle(&town, 1, 3, &at(4.0, 0));
        step(&town, &mut people, &[], &at(9.5, 1));
        let goal = people[0].goal.unwrap();
        people[0].position = goal + Vec3::new(0.0, 0.0, 0.6);
        for (reached, doing) in [
            (None, Doing::Going),
            (Some(goal + Vec3::X), Doing::Going),
            (Some(goal), Doing::There),
            (None, Doing::Going),
        ] {
            people[0].reached = reached;
            step(&town, &mut people, &[], &at(9.5, 2));
            assert_eq!(people[0].doing, doing, "{reached:?}");
        }
    }

    #[test]
    fn a_role_has_its_own_hours() {
        let mut town = town();
        town.spots[10].role = "watchman".into();
        town.timetables.push(Timetable {
            role: "watchman".into(),
            entries: [(5.0, HOME), (21.0, WORK)]
                .map(|(hour, kind)| Entry {
                    hour,
                    kind: kind.into(),
                    chance: 1.0,
                })
                .into(),
        });
        let people = settle(&town, 20, 3, &at(24.5, 0));
        let up: Vec<u32> = (people.iter())
            .filter(|p| town.spot(p.spot).is_some_and(|s| s.kind == WORK))
            .map(|p| p.work)
            .collect();
        assert_eq!(up, [10, 10, 10], "past midnight");
    }
}
