//! What og.GlobalIllumination traces the fields drawn as
//! ([`og_render::TracedGround`]), made away from the frame.
//!
//! A terrain that joins others arrives with it. When the light starts among
//! terrains already drawn, its probes wait until each of them has it. A
//! drawn terrain that is edited is traced as it was until that of its new
//! ground is made: edited again meanwhile, what is in hand is finished first,
//! so digging on and on never holds the light back for good. A capture waits
//! for the newest. Of one that has none (its data replaced whole, a cook's
//! first edit, or edits that kept it waited for too long) the renderer builds
//! it in the frame.

use super::{Drawn, FIELD_SAMPLES, LATENCY_TICKS, Streamer, Tiles};
#[cfg(not(target_arch = "wasm32"))]
use super::{Made, Work, is};
use og_render::{RenderScene, TerrainData, Traced, TracedGround, TracedGroundBuild};

/// Whether the light traces the terrains drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Light {
    #[default]
    Off,
    /// From when each of them has what it is traced as.
    Waits,
    On,
}

/// What is made of a terrain, for a checkpoint too.
#[derive(Clone)]
pub(super) struct Asked {
    pub field: TerrainData,
    /// `field` is the terrain's still.
    pub newest: bool,
    /// The tick a scripted run has it at.
    pub due: u64,
}

/// One terrain's being made.
pub(super) struct Tracing {
    pub asked: Asked,
    /// Its job on a worker.
    #[cfg(not(target_arch = "wasm32"))]
    pub sent: Option<(u64, std::sync::Arc<()>)>,
    /// The work itself, where no thread took it.
    pub job: Option<Box<TracedGroundBuild>>,
    pub done: Option<TracedGround>,
}

/// The ticks after which a scripted run has what `field` is traced as: a
/// larger one is traced at no more of its samples.
fn trace_ticks(field: &TerrainData) -> u64 {
    LATENCY_TICKS + TracedGroundBuild::new(field.clone()).samples() / FIELD_SAMPLES
}

impl Streamer {
    /// Whether the light waits for the terrains drawn.
    pub(crate) fn light_waits(&self) -> bool {
        self.light == Light::Waits
    }

    /// Makes what the drawn fields are traced as when the frame's light
    /// traces them (`lit`), and hands the scene what is made: on the display
    /// when it is, in a scripted run at its tick, waited for then; all of the
    /// newest, waited for, when `settle`.
    pub(super) fn trace(
        &mut self,
        drawn: &[Drawn],
        scene: &mut RenderScene,
        lit: bool,
        settle: bool,
        over: &impl Fn() -> bool,
    ) {
        if !lit {
            self.light = Light::Off;
            self.tracing.clear();
            self.asked.clear();
            return;
        }
        if self.light == Light::Off {
            self.light = Light::Waits;
        }
        let lacks = |scene: &RenderScene, d: &Drawn| {
            matches!(d.tiles, Tiles::Field(_))
                && !scene.traced_terrain(d.render).is_some_and(Traced::newest)
        };
        let need: Vec<&Drawn> = drawn.iter().filter(|d| lacks(scene, d)).collect();
        self.tracing
            .retain(|i, t| (t.asked.newest || !settle) && need.iter().any(|d| d.index == *i));
        self.asked.retain(|_, a| a.newest || !settle);
        for d in &need {
            if let Some(field) = scene.terrain(d.render)
                && !self.tracing.contains_key(&d.index)
            {
                self.start_tracing(d.index, field.clone());
            }
        }
        self.asked.clear();
        self.traced_now(settle, over);
        let (tick, by_tick) = (self.frame, self.by_tick);
        for d in need {
            let ready = |t: &Tracing| settle || !by_tick || tick >= t.asked.due;
            if let Some((ground, newest)) = (self.tracing.get_mut(&d.index))
                .filter(|t| ready(t))
                .and_then(|t| Some((t.done.take()?, t.asked.newest)))
            {
                self.tracing.remove(&d.index);
                scene.trace_terrain(d.render, ground, newest);
            }
        }
        if !drawn
            .iter()
            .any(|d| lacks(scene, d) && !self.overdue(d) && !self.arriving(d.index))
        {
            self.light = Light::On;
        }
    }

    /// Terrain `index` was edited in place. What is made of its old ground is
    /// finished first, unless something waits for the newest.
    pub(super) fn retrace(&mut self, index: usize, was: Option<Tracing>) {
        if self.arriving(index) || self.light_waits() {
            self.asked.remove(&index);
        } else if let Some(mut t) = was {
            t.asked.newest = false;
            self.tracing.insert(index, t);
        } else if let Some(a) = self.asked.get_mut(&index) {
            a.newest = false;
        }
    }

    /// Starts terrain `index`'s, on a worker where there is one: what a
    /// restored checkpoint's was making, else that of `field`.
    fn start_tracing(&mut self, index: usize, field: TerrainData) {
        let asked = self.asked.remove(&index).unwrap_or_else(|| Asked {
            due: self.frame + trace_ticks(&field),
            field,
            newest: true,
        });
        let job = Box::new(TracedGroundBuild::new(asked.field.clone()));
        #[cfg(not(target_arch = "wasm32"))]
        let (sent, job) = match self.send((index, 0), Work::Traced(job)) {
            Ok(sent) => (Some(sent), None),
            Err(Work::Traced(job)) => (None, Some(job)),
            Err(_) => (None, None),
        };
        #[cfg(target_arch = "wasm32")]
        let job = Some(job);
        self.tracing.insert(
            index,
            Tracing {
                asked,
                #[cfg(not(target_arch = "wasm32"))]
                sent,
                job,
                done: None,
            },
        );
    }

    /// Waits for those due, and goes on with those no thread took.
    fn traced_now(&mut self, settle: bool, over: &impl Fn() -> bool) {
        let (tick, by_tick) = (self.frame, self.by_tick);
        let must = |due: u64| settle || (by_tick && tick >= due);
        #[cfg(not(target_arch = "wasm32"))]
        while self
            .tracing
            .values()
            .any(|t| t.job.is_none() && t.done.is_none() && must(t.asked.due))
            && self.receive()
        {}
        for t in self.tracing.values_mut() {
            while t.done.is_none()
                && (must(t.asked.due) || !over())
                && let Some(job) = &mut t.job
            {
                t.done = job.step();
            }
        }
    }

    /// Waits for the next thing a worker makes and puts it where it is
    /// awaited: a tile, for the next that takes tiles. Whether one came.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn receive(&mut self) -> bool {
        let Some(Ok((id, key, made))) = self.worker.as_ref().map(|w| w.done.recv()) else {
            return false;
        };
        match made {
            Made::Beside(horizon) => {
                if let Some(s) = self.shading.get_mut(&key).filter(|s| is(&s.sent, id)) {
                    s.done = Some(horizon);
                }
            }
            Made::Traced(ground) => {
                if let Some(t) = self.tracing.get_mut(&key.0).filter(|t| is(&t.sent, id)) {
                    t.done = Some(ground);
                }
            }
            tile => self.early.push((id, key, tile)),
        }
        true
    }
}
