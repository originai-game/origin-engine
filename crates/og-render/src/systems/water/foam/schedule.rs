//! When the foam field steps: at fixed steps of the tick's time, never
//! the wall's. A step is one [`STEP`] of tick time; a frame runs every step
//! since the last it ran. The history restarts (empty) and is warmed up
//! over [`WARM`] of tick time before the frame on a fresh field, a new
//! sea, a jump back in time (a restore) or a jump forward of more than
//! [`GAP`] steps, so a frame is a function of the tick, the camera and the
//! water whatever the wall clock: [`schedule`] is that rule.

/// One step of the tick's time (s).
pub(super) const STEP: f64 = 1.0 / 30.0;
/// The cover's decay (1/s; web-ocean's 0.22): τ about 4.5 s.
pub(super) const DECAY: f32 = 0.22;
/// The film's decay (1/s): the lace a whitecap leaves once its bubbles
/// burst, τ 10 s.
pub(super) const LACE_DECAY: f32 = 0.1;
/// How fast a source keeps piling foam up while it lays it (1/s).
pub(super) const GROWTH: f32 = 1.0;
/// The warm-up after a restart: three of the film's τ, where what is
/// left of the oldest film is 5 % (and of the cover under 0.2 %).
const WARM: f64 = 3.0 / LACE_DECAY as f64;
/// The warm-up's last steps run every step; before them every
/// [`COARSE`]th step (the older foam is a faint fraction of the newer).
const FINE: i64 = 60;
const COARSE: i64 = 8;
/// A jump forward of more steps than this restarts the history.
const GAP: i64 = FINE;
/// A step back of up to this many steps (a frame between ticks after one
/// at the tick, under a tick of a 4 Hz game) keeps the history; further
/// back (a restore) restarts it.
const HOLD: i64 = 8;
/// The most steps one frame records (a warm-up's, some 170).
pub(super) const MAX_STEPS: usize = 192;

/// The steps of a warm-up ending at step `now`: each the index of the
/// [`STEP`] it arrives at and the steps it spans since the one before.
/// Every [`COARSE`]th step from [`WARM`] before `now`, then every step of
/// the last [`FINE`]. Aligned to absolute step indices, so the same `now`
/// gives the same schedule.
fn warm_steps(now: i64) -> Vec<(i64, i64)> {
    let warm = (WARM / STEP).round() as i64;
    let fine_from = now - FINE + 1;
    let first = (now - warm).div_euclid(COARSE) * COARSE;
    let coarse = (first..fine_from).step_by(COARSE as usize);
    let mut out: Vec<(i64, i64)> = Vec::new();
    for k in coarse.chain(fine_from..=now) {
        let span = out.last().map_or(COARSE, |&(last, _)| k - last);
        out.push((k, span));
    }
    out
}

/// The steps that bring a history last stepped at `last` to step `now`,
/// and whether the history restarts first: each step since `last` when
/// `now` is at most [`GAP`] ahead, none when it is at most [`HOLD`]
/// behind (it holds), otherwise the warm-up of a restart.
pub(super) fn schedule(last: Option<i64>, now: i64) -> (Vec<(i64, i64)>, bool) {
    match last {
        Some(last) if now >= last && now - last <= GAP => {
            (((last + 1)..=now).map(|k| (k, 1)).collect(), false)
        }
        Some(last) if now < last && last - now <= HOLD => (Vec::new(), false),
        _ => (warm_steps(now), true),
    }
}
