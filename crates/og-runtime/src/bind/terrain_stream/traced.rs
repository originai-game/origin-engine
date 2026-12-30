//! What og.GlobalIllumination traces the terrains drawn as
//! ([`og_render::TracedGround`]), made away from the frame.
//!
//! A terrain that joins others arrives with it. When the light starts among
//! terrains already drawn, its probes wait until each of them has it. After
//! an edit it follows the ground in that frame; a drawn terrain that has none
//! by then, as one whose edits kept it waited for too long, has it made in
//! that frame.

use super::{Drawn, Streamer, Tiles, field_ticks};
#[cfg(not(target_arch = "wasm32"))]
use super::{Made, Work, is};
use og_bundle::runtime::CookedTerrain;
use og_render::{RenderScene, TerrainData, TracedGround, TracedGroundBuild};

/// The ground of a terrain drawn: its field in memory, or its cooked tiles, of
/// which a coarse level is decoded where the work is done.
pub(super) enum Ground {
    Field(TerrainData),
    Cooked(CookedTerrain),
}

impl Ground {
    pub fn build(self) -> TracedGroundBuild {
        TracedGroundBuild::new(match self {
            Ground::Field(field) => field,
            // One that does not decode says so where its tiles are drawn.
            Ground::Cooked(c) => (c.coarse_field(TracedGroundBuild::QUADS))
                .unwrap_or_else(|_| TerrainData::flat(c.layout.size, 2, 2)),
        })
    }
}

/// Whether the light traces the terrains drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Light {
    #[default]
    Off,
    /// From when each of them has what it is traced as.
    Waits,
    On,
}

/// One terrain's being made.
pub(super) struct Tracing {
    /// Its job on a worker.
    #[cfg(not(target_arch = "wasm32"))]
    pub sent: Option<(u64, std::sync::Arc<()>)>,
    /// The tick a scripted run has it at.
    pub due: u64,
    /// The work itself, where no thread took it.
    pub job: Option<Box<TracedGroundBuild>>,
    pub done: Option<TracedGround>,
}

impl Streamer {
    /// Whether the light waits for the terrains drawn.
    pub(crate) fn light_waits(&self) -> bool {
        self.light == Light::Waits
    }

    /// Makes what the drawn fields that need it are traced as when the
    /// frame's light traces them (`lit`), and hands the scene what is made:
    /// on the display when it is, in a scripted run at its tick, waited for
    /// then; all of it, waited for, when `settle`.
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
            return;
        }
        if self.light == Light::Off {
            self.light = Light::Waits;
        }
        for d in drawn {
            scene.retrace_terrain(d.render);
        }
        let lacks = |s: &Streamer, scene: &RenderScene, d: &Drawn| {
            scene.traced_terrain(d.render).is_none() && !s.overdue(d)
        };
        let need: Vec<&Drawn> = drawn
            .iter()
            .filter(|d| {
                // One restored to its cook is made again beside the frame.
                let waited = self.light == Light::Waits || self.arriving(d.index);
                lacks(self, scene, d) && (waited || matches!(d.tiles, Tiles::Cooked(_)))
            })
            .collect();
        self.tracing
            .retain(|i, _| need.iter().any(|d| d.index == *i));
        for d in &need {
            if self.tracing.contains_key(&d.index) {
                continue;
            }
            let ground = match (scene.terrain(d.render), &d.tiles) {
                (Some(field), _) => Ground::Field(field.clone()),
                (None, Tiles::Cooked(c)) => Ground::Cooked(c.clone()),
                (None, Tiles::Field(_)) => continue,
            };
            self.start_tracing(d, ground);
        }
        self.traced_now(settle, over);
        let (tick, by_tick) = (self.frame, self.by_tick);
        for d in need {
            let ready = |t: &Tracing| t.done.is_some() && (settle || !by_tick || tick >= t.due);
            if let Some(ground) = (self.tracing.get_mut(&d.index))
                .filter(|t| ready(t))
                .and_then(|t| t.done.take())
            {
                self.tracing.remove(&d.index);
                scene.trace_terrain(d.render, ground);
            }
        }
        if !drawn
            .iter()
            .any(|d| lacks(self, scene, d) && !self.arriving(d.index))
        {
            self.light = Light::On;
        }
        if self.light == Light::On {
            for d in drawn {
                if (self.edited.contains(&d.index) || self.overdue(d))
                    && scene.traced_terrain(d.render).is_none()
                    && let Some(field) = scene.terrain(d.render)
                {
                    let ground = TracedGroundBuild::new(field.clone()).finish();
                    scene.trace_terrain(d.render, ground);
                }
            }
        }
    }

    /// Starts `d`'s, made from `ground`, on a worker where there is one.
    fn start_tracing(&mut self, d: &Drawn, ground: Ground) {
        let (index, layout) = (d.index, d.tiles.layout());
        let due = (self.trace_due.remove(&index))
            .unwrap_or(self.frame + field_ticks(layout.columns, layout.rows));
        #[cfg(not(target_arch = "wasm32"))]
        let (sent, job) = match self.send((index, 0), Work::Traced(Box::new(ground))) {
            Ok(sent) => (Some(sent), None),
            Err(Work::Traced(ground)) => (None, Some(Box::new(ground.build()))),
            Err(_) => (None, None),
        };
        #[cfg(target_arch = "wasm32")]
        let job = Some(Box::new(ground.build()));
        self.tracing.insert(
            index,
            Tracing {
                #[cfg(not(target_arch = "wasm32"))]
                sent,
                due,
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
            .any(|t| t.job.is_none() && t.done.is_none() && must(t.due))
            && self.receive()
        {}
        for t in self.tracing.values_mut() {
            while t.done.is_none()
                && (must(t.due) || !over())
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
