//! Hydraulic state lives in the simulation snapshot. Cells, water in flight and
//! how high the banks are wet travel with a save; terrain and river geometry belong to their assets.
use glam::Vec3;
use og_core::bytes::{ByteReader, ByteWriter};
use og_ecs::StateBlock;
use og_env::river::River;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub(super) struct Currents(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    rivers: Vec<Flow>,
    /// Where each lake and sea stands (m, world y) and how high over that its
    /// shore is still wet, by its body's key.
    shores: BTreeMap<(u64, u32), [f32; 2]>,
    // Derived for this tick only. Multiple bodies can share one course.
    targets: BTreeMap<(u64, u32), usize>,
    restored: bool,
}

type Parcel = (usize, f32, [f32; 3]);
type Decoded = (Vec<Flow>, BTreeMap<(u64, u32), [f32; 2]>);

enum Flow {
    Live(Arc<River>),
    Saved(Vec3, u64, Vec<[f32; 4]>, Vec<Parcel>, Vec<f32>),
}

fn signature(r: &River) -> u64 {
    let mut hash = og_core::hash::StableHasher::new();
    for (i, p) in r.points().iter().enumerate() {
        for v in (*p - r.points()[0]).to_array().into_iter().chain([
            r.widths()[i],
            r.depths()[i],
            r.speeds()[i],
        ]) {
            hash.write_u32(v.to_bits());
        }
    }
    hash.finish()
}

impl Currents {
    pub(super) fn read(&self, bed: &Arc<River>) -> Arc<River> {
        let state = self.0.lock().expect("river state");
        for flow in &state.rivers {
            match flow {
                Flow::Live(r) if r.same_course(bed) => return r.clone(),
                Flow::Saved(origin, key, cells, airborne, banks)
                    if *origin == bed.points()[0] && *key == signature(bed) =>
                {
                    let mut r = (**bed).clone();
                    if r.restore_columns(cells, airborne, banks) {
                        return Arc::new(r);
                    }
                }
                _ => {}
            }
        }
        // A game that lowers a river gives it another path, speed or bed. Its
        // banks are the ones the last one wet.
        let before = state.rivers.iter().find_map(|flow| match flow {
            Flow::Live(r) if r.same_line(bed) => Some(r),
            _ => None,
        });
        let mut river = bed.clone();
        if let Some(before) = before {
            Arc::make_mut(&mut river).wetted_by(before);
        }
        river
    }

    pub(super) fn publish(
        &self,
        rivers: Vec<Arc<River>>,
        targets: BTreeMap<(u64, u32), usize>,
    ) -> bool {
        let mut state = self.0.lock().expect("river state");
        let changed = !rivers.is_empty() || !state.rivers.is_empty();
        state.rivers = rivers.into_iter().map(Flow::Live).collect();
        state.targets = targets;
        changed
    }

    /// Wet the shores of the lakes and seas that now stand at `levels`, and
    /// dry what they have left as [`River::soak`] does.
    pub(super) fn soak(&self, levels: &[((u64, u32), f32)], dt: f32, dry_time: f32) {
        let mut state = self.0.lock().expect("river state");
        let shores = std::mem::take(&mut state.shores);
        let keep = River::keeps_wet(dt, dry_time);
        state.shores = (levels.iter())
            .map(|&(key, level)| {
                let [was, wet] = shores.get(&key).copied().unwrap_or([level, 0.0]);
                (key, [level, (was + wet - level).max(0.0) * keep])
            })
            .collect();
    }

    /// How high over its level the shore of that lake or sea is still wet (m).
    pub(super) fn soaked(&self, key: (u64, u32)) -> f32 {
        let state = self.0.lock().expect("river state");
        state.shores.get(&key).map_or(0.0, |[_, wet]| *wet)
    }

    pub(super) fn react(&self, drag: &[og_physics::RiverDrag]) {
        let mut state = self.0.lock().expect("river state");
        let targets = std::mem::take(&mut state.targets);
        for sample in drag {
            if let Some(&i) = targets.get(&sample.water)
                && let Flow::Live(course) = &mut state.rivers[i]
            {
                Arc::make_mut(course).apply_impulse(sample.point, sample.impulse);
            }
        }
    }

    pub(super) fn restored(&self) -> bool {
        std::mem::take(&mut self.0.lock().expect("river state").restored)
    }
}

pub(crate) fn attach(
    mount: crate::engine::Mount<'_>,
    world: &mut og_ecs::World,
) -> Result<(), String> {
    let state = mount.modules.water.currents.clone();
    match world.add_state_block("og.river", Box::new(state)) {
        Ok(()) => Ok(()),
        Err(e) if e.reason().contains("already added") => Ok(()),
        Err(e) => Err(e.reason().to_string()),
    }
}

fn write_parcels(w: &mut ByteWriter<'_>, parcels: impl Iterator<Item = Parcel> + Clone) {
    w.length(parcels.clone().count());
    for (reach, time, values) in parcels {
        w.length(reach);
        w.f32(time);
        for value in values {
            w.f32(value);
        }
    }
}

fn write_banks(w: &mut ByteWriter<'_>, banks: &[f32]) {
    w.length(banks.len());
    for &height in banks {
        w.f32(height);
    }
}

impl StateBlock for Currents {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let state = self.0.lock().expect("river state");
        let mut bytes = Vec::new();
        let mut w = ByteWriter::new(&mut bytes);
        w.length(state.rivers.len());
        for flow in &state.rivers {
            match flow {
                Flow::Live(r) => {
                    w.vec3(r.points()[0]);
                    w.u64(signature(r));
                    w.length(r.columns().count());
                    for value in r.columns().flatten() {
                        w.f32(value);
                    }
                    write_parcels(&mut w, r.airborne());
                    write_banks(&mut w, r.wet_banks());
                }
                Flow::Saved(origin, key, cells, parcels, banks) => {
                    w.vec3(*origin);
                    w.u64(*key);
                    w.length(cells.len());
                    for value in cells.iter().flatten() {
                        w.f32(*value);
                    }
                    write_parcels(&mut w, parcels.iter().copied());
                    write_banks(&mut w, banks);
                }
            }
        }
        w.length(state.shores.len());
        for (&(entity, sub_id), shore) in &state.shores {
            w.u64(entity);
            w.u32(sub_id);
            shore.iter().for_each(|&v| w.f32(v));
        }
        writer
            .write_all(&bytes)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn std::any::Any + Send>> {
        let mut r = ByteReader::new(bytes, "river state");
        let mut rivers = Vec::new();
        for _ in 0..r.count(28)? {
            let origin = r.vec3()?;
            let key = r.u64()?;
            let mut cells = Vec::new();
            for _ in 0..r.count(16)? {
                let cell = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
                if cell[0] < 0.0 || !cell.iter().all(|v| v.is_finite()) {
                    return Err(r.error("invalid water column"));
                }
                cells.push(cell);
            }
            let mut airborne = Vec::new();
            for _ in 0..r.count(20)? {
                let reach = r.u32()? as usize;
                let time = r.f32()?;
                let values = [r.f32()?, r.f32()?, r.f32()?];
                if !time.is_finite()
                    || time <= 0.0
                    || values[0] <= 0.0
                    || !values.iter().all(|v| v.is_finite())
                {
                    return Err(r.error("invalid airborne water"));
                }
                airborne.push((reach, time, values));
            }
            let mut banks = Vec::new();
            for _ in 0..r.count(4)? {
                let height = r.f32()?;
                if !height.is_finite() {
                    return Err(r.error("invalid wet bank"));
                }
                banks.push(height);
            }
            rivers.push(Flow::Saved(origin, key, cells, airborne, banks));
        }
        let mut shores = BTreeMap::new();
        for _ in 0..r.count(20)? {
            let key = (r.u64()?, r.u32()?);
            let shore = [r.f32()?, r.f32()?];
            if !shore.iter().all(|v| v.is_finite()) {
                return Err(r.error("invalid wet shore"));
            }
            shores.insert(key, shore);
        }
        r.finish()?;
        Ok(Box::new((rivers, shores)))
    }

    fn apply(&mut self, decoded: Option<Box<dyn std::any::Any + Send>>) {
        let (rivers, shores) = decoded
            .map(|d| *d.downcast::<Decoded>().expect("decoded rivers"))
            .unwrap_or_default();
        *self.0.lock().expect("river state") = State {
            rivers,
            shores,
            targets: BTreeMap::new(),
            restored: true,
        };
    }

    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        self.decode(bytes)?;
        Ok(og_core::block_form::BlockForm::Global)
    }

    fn shift(&mut self, shift: &og_ecs::Shift) {
        let mut state = self.0.lock().expect("river state");
        for [level, _] in state.shores.values_mut() {
            *level += shift.d.as_vec3().y;
        }
        for flow in &mut state.rivers {
            match flow {
                Flow::Live(r) => *r = Arc::new(r.translated(shift.d.as_vec3())),
                Flow::Saved(origin, ..) => *origin += shift.d.as_vec3(),
            }
        }
    }
}

#[test]
fn river_drag_is_applied_once_to_a_shared_course_and_replays_after_restore() {
    use glam::Vec2;
    use og_physics::{RiverDrag, WaterBody, WaterShape};
    let bed = Arc::new(River::new(&[-Vec3::X * 8., Vec3::ZERO, Vec3::Z * 8.], 4., 1.).unwrap());
    let water = super::ModuleState::default();
    let drag = [RiverDrag {
        water: (3, 2),
        point: Vec2::new(-4., 0.),
        impulse: Vec2::new(0.05, -0.03),
    }];
    let step = || {
        let mut bodies = [1, 2].map(|sub_id| WaterBody {
            entity: 3,
            sub_id,
            position: Vec3::ZERO,
            depth: 3.,
            shape: WaterShape::River(water.current(&bed)),
            stirred: Default::default(),
        });
        water.advance(&mut bodies, 1. / 60., 60.);
        let before = water.current(&bed);
        let mut expected = (*before).clone();
        expected.apply_impulse(drag[0].point, drag[0].impulse);
        assert_ne!(*before, expected);
        water.react(&drag);
        water.react(&drag);
        assert_eq!(*water.current(&bed), expected);
    };
    let mut state = water.currents.clone();
    step();
    let mut saved = Vec::new();
    state.save(&mut saved).unwrap();
    step();
    let expected = water.current(&bed);
    state.apply(Some(state.decode(&saved).unwrap()));
    step();
    assert_eq!(water.current(&bed), expected);
}

/// A tributary rises with the river it joins, whichever of them is first.
#[test]
fn a_tributary_ends_as_the_river_it_joins_stands() {
    use glam::Vec2;
    use og_env::river::Station;
    use og_physics::{WaterBody, WaterShape};
    let course = |points: [Vec3; 2], bed: &dyn Fn(Vec3) -> f32| {
        let stations = points.map(|at| Station {
            at,
            width: 4.,
            depth: 1.,
            speed: 1.,
            white: 0.,
            flow: None,
        });
        Arc::new(River::over_bed(&stations, Some(bed)).unwrap())
    };
    // The one it joins is dammed below where they meet.
    let dam = |p: Vec3| if (p.x - 16.).abs() < 1. { 0.1 } else { -1. };
    let main = course([Vec3::ZERO, Vec3::X * 24.], &dam);
    let side = course([Vec3::new(10., 0., 16.), Vec3::X * 10.], &|_| -1.);
    let run = |order: [&Arc<River>; 2]| {
        let water = super::ModuleState::default();
        for _ in 0..600 {
            let mut bodies = order.map(|bed| WaterBody {
                entity: 3,
                sub_id: u32::from(Arc::ptr_eq(bed, &side)),
                position: Vec3::ZERO,
                depth: 1.,
                shape: WaterShape::River(water.current(bed)),
                stirred: Default::default(),
            });
            water.advance(&mut bodies, 1. / 60., 60.);
        }
        [&main, &side].map(|bed| water.current(bed))
    };
    let [joined, mouth] = run([&main, &side]);
    assert_eq!(run([&side, &main]), [joined.clone(), mouth.clone()]);
    let at = Vec2::new(10., 1.);
    let [joined, mouth] = [joined, mouth].map(|river| river.at(at).unwrap().level);
    assert!(
        joined > 0.1 && (mouth - joined).abs() < 0.03,
        "{mouth} {joined}"
    );
}

#[test]
fn restore_resumes_at_the_saved_discharge() {
    let bed = Arc::new(
        River::new(
            &[
                Vec3::ZERO,
                Vec3::X * 8.,
                Vec3::new(8.5, -3., 0.),
                Vec3::new(16., -3., 0.),
            ],
            3.,
            2.,
        )
        .unwrap(),
    );
    let mut flow = (*bed).clone();
    flow.advance(0.1);
    assert!(flow.airborne().next().is_some());
    let mut state = Currents::default();
    state.publish(vec![Arc::new(flow.clone())], BTreeMap::new());
    let mut bytes = Vec::new();
    state.save(&mut bytes).unwrap();
    state.publish(Vec::new(), BTreeMap::new());
    assert!(state.decode(&bytes[..bytes.len() - 1]).is_err());
    state.apply(Some(state.decode(&bytes).unwrap()));
    let mut restored = state.read(&bed);
    assert_ne!(restored, bed);
    Arc::make_mut(&mut restored).advance(0.03);
    flow.advance(0.03);
    assert_eq!(*restored, flow);
}

#[test]
fn a_shore_the_tide_leaves_dries_and_a_save_keeps_it_wet() {
    let water = super::ModuleState::default();
    let run = |level: f32, ticks: u32| {
        for _ in 0..ticks {
            let mut bodies = [og_physics::WaterBody {
                entity: 7,
                sub_id: 1,
                position: Vec3::Y * level,
                depth: 3.,
                shape: og_physics::WaterShape::Plane {
                    extent: None,
                    shore: None,
                },
                stirred: Default::default(),
            }];
            water.advance(&mut bodies, 1. / 60., 60.);
        }
        water.soaked(7, 1)
    };
    assert_eq!(run(2., 5), 0.);
    let ebbed = run(1.5, 60);
    assert!((0.45..0.5).contains(&ebbed), "{ebbed}");
    let mut state = water.currents.clone();
    let mut saved = Vec::new();
    state.save(&mut saved).unwrap();
    let dry = run(1.5, 3600);
    assert!(dry < 0.03, "{dry}");
    state.apply(Some(state.decode(&saved).unwrap()));
    assert_eq!(run(1.5, 3600), dry);
    // The next tide wets it again.
    assert_eq!(run(2., 1), 0.);
}

#[test]
fn a_river_given_a_lower_course_leaves_its_banks_wet() {
    let water = super::ModuleState::default();
    let course = |level: f32| {
        let stations = [0., 12., 24.].map(|x| og_env::river::Station {
            at: Vec3::new(x, level, 0.),
            width: 4.,
            depth: 1.,
            speed: 1.,
            white: 0.,
            flow: None,
        });
        Arc::new(River::over_bed(&stations, Some(&|_| -2.)).unwrap())
    };
    let run = |bed: &Arc<River>, ticks: u32| {
        for _ in 0..ticks {
            let mut bodies = [og_physics::WaterBody {
                entity: 7,
                sub_id: 0,
                position: Vec3::ZERO,
                depth: 3.,
                shape: og_physics::WaterShape::River(water.current(bed)),
                stirred: Default::default(),
            }];
            water.advance(&mut bodies, 1. / 60., 60.);
        }
        water.current(bed).soaked(1)
    };
    assert!(run(&course(0.), 5) < 0.01);
    let low = course(-0.5);
    let wet = run(&low, 60);
    assert!((0.44..0.5).contains(&wet), "{wet}");
    let dry = run(&low, 3600);
    assert!(dry < 0.03, "{dry}");
}
