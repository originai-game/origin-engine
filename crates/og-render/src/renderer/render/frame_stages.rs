//! The frame's CPU stages in order, each timed with the renderer's clock
//! ([`Renderer::stage_timings`]): where a frame's `render` call spends its
//! time before, during and after its graph's encoding. Measurement only:
//! nothing drawn depends on it, and without a clock it reads no time.

use super::*;

#[cfg(all(feature = "frame-bench", target_os = "linux"))]
fn thread_ms() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the call writes a single timespec into the local variable.
    let result = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(result, 0);
    ts.tv_sec as f64 * 1000.0 + ts.tv_nsec as f64 / 1e6
}

/// The stages a frame has finished, and when the current one began.
pub(super) struct Stages {
    clock: Option<fn() -> f64>,
    at: f64,
    #[cfg(all(feature = "frame-bench", target_os = "linux"))]
    cpu: f64,
    pub done: Vec<PassTiming>,
}

impl Stages {
    /// The first stage begins now.
    pub fn start(clock: Option<fn() -> f64>) -> Stages {
        Stages {
            clock,
            at: clock.map_or(0.0, |c| c()),
            #[cfg(all(feature = "frame-bench", target_os = "linux"))]
            cpu: thread_ms(),
            done: Vec::new(),
        }
    }

    /// Ends the current stage as `name`; the next begins now.
    pub fn end(&mut self, name: &'static str) {
        if let Some(c) = self.clock {
            let now = c();
            #[cfg(all(feature = "frame-bench", target_os = "linux"))]
            {
                let cpu = thread_ms();
                og_lanes::bench::stage(name, self.at, now, cpu - self.cpu);
                self.cpu = cpu;
            }
            self.done.push(PassTiming {
                name: name.to_string(),
                start: self.at,
                ms: (now - self.at).max(0.0),
            });
            self.at = now;
        }
    }
}
