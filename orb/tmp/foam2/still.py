def ed(f,rs):
    f='/tmp/wl/'+f; s=open(f).read()
    for a,b in rs:
        assert s.count(a)==1,(f,s.count(a),a[:80]); s=s.replace(a,b)
    open(f,'w').write(s)
ed('crates/og-runtime/src/bind/water/currents.rs',[
("""struct State {
    rivers: Vec<Flow>,
""","""struct State {
    rivers: Vec<Flow>,
    /// Where each lake and sea stands (m, world y) and how high over that its
    /// shore is still wet, by its body's key.
    shores: BTreeMap<(u64, u32), [f32; 2]>,
"""),
("""    pub(super) fn react(&self""","""    /// Wet the shores of the lakes and seas that now stand at `levels`, and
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

    pub(super) fn react(&self"""),
("""        writer
            .write_all(&bytes)
""","""        w.length(state.shores.len());
        for (&(entity, sub_id), shore) in &state.shores {
            w.u64(entity);
            w.u32(sub_id);
            shore.iter().for_each(|&v| w.f32(v));
        }
        writer
            .write_all(&bytes)
"""),
("""        r.finish()?;
        Ok(Box::new(rivers))
""","""        let mut shores = BTreeMap::new();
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
"""),
("""        let rivers = decoded
            .map(|d| *d.downcast::<Vec<Flow>>().expect("decoded rivers"))
            .unwrap_or_default();
""","""        let (rivers, shores) = decoded
            .map(|d| *d.downcast::<Decoded>().expect("decoded rivers"))
            .unwrap_or_default();
"""),
("""            rivers,
            targets: BTreeMap::new(),
""","""            rivers,
            shores,
            targets: BTreeMap::new(),
"""),
("""        for flow in &mut self.0.lock().expect("river state").rivers {
""","""        let mut state = self.0.lock().expect("river state");
        for [level, _] in state.shores.values_mut() {
            *level += shift.d.as_vec3().y;
        }
        for flow in &mut state.rivers {
"""),
("""type Parcel = (usize, f32, [f32; 3]);
""","""type Parcel = (usize, f32, [f32; 3]);
type Decoded = (Vec<Flow>, BTreeMap<(u64, u32), [f32; 2]>);
"""),
])
ed('crates/og-env/src/river.rs',[
("        let keep = og_core::math::exp(-3.0 * dt / dry_time.max(0.1));\n","        let keep = Self::keeps_wet(dt, dry_time);\n"),
("""    /// Wet the banks as high""","""    /// How much of the height it wet a shore keeps `dt` seconds after the
    /// water left it: a twentieth after `dry_time`.
    pub fn keeps_wet(dt: f32, dry_time: f32) -> f32 {
        og_core::math::exp(-3.0 * dt / dry_time.max(0.1))
    }

    /// Wet the banks as high"""),
])
ed('crates/og-runtime/src/bind/water.rs',[
("""    /// Runs the rivers on by `dt`, their banks drying in `dry_time` seconds.
""","""    /// How high over its level a lake's or sea's shore is still wet from when
    /// it stood higher (m); a river's course knows its own.
    pub(crate) fn soaked(&self, entity: u64, sub_id: u32) -> f32 {
        self.currents.soaked((entity, sub_id))
    }

    /// Runs the rivers on by `dt`; the banks and shores the water has left dry
    /// in `dry_time` seconds.
"""),
("""        let mut next: Vec<Arc<River>> = Vec::new();
""","""        let levels: Vec<_> = (bodies.iter())
            .filter(|body| !matches!(body.shape, og_physics::WaterShape::River(_)))
            .map(|body| (body.key(), body.position.y))
            .collect();
        self.currents.soak(&levels, dt, dry_time);
        let mut next: Vec<Arc<River>> = Vec::new();
"""),
])
ed('crates/og-render/src/systems/water/body.rs',[
("""    /// Its form: the geometry and the sources of its waves and foam.
    pub form: WaterForm,
""","""    /// How high over its level its shore is still wet from when it stood
    /// higher (m); a river's course has its own.
    pub soaked: f32,
    /// Its form: the geometry and the sources of its waves and foam.
    pub form: WaterForm,
"""),
("""            disturbance: 1.0,
            form:""","""            disturbance: 1.0,
            soaked: 0.0,
            form:"""),
])
ed('crates/og-runtime/src/present/atmosphere/water.rs',[
("""        disturbance: w.disturbance.max(0.0),
        form,
""","""        disturbance: w.disturbance.max(0.0),
        soaked: 0.0,
        form,
"""),
("""            for b in &mut scene.world.water[start..] {
                b.wakes.clone_from(&wakes);
            }
""","""            let state = crate::engine::engine(engine).ok();
            for (sub_id, b) in scene.world.water[start..].iter_mut().enumerate() {
                b.wakes.clone_from(&wakes);
                // In the order the tick's bodies have them (`waters_cached`).
                b.soaked = state.as_ref().map_or(0.0, |eng| {
                    eng.modules.water.soaked(row.entity, sub_id as u32)
                });
            }
"""),
])
ed('crates/og-render/src/systems/water/shore.rs',[
("                    [at.y, film * DAMP_OVER_FILM, film, gate],\n","                    [at.y, film * DAMP_OVER_FILM + b.soaked, film, gate],\n"),
("""/// [`SHORES`] bodies nearest `eye` (frame) but rivers, its rest level, its
/// wet and film heights over it and its gate,""","""/// [`SHORES`] bodies nearest `eye` (frame) but rivers, its rest level, its
/// wet height over it (with what is still wet from when it stood higher), its
/// film's and its gate,"""),
])
ed('crates/og-render-data/shaders/weather_surface.wgsl',[
("""    let top = e.y * share;
""","""    // (What it left as it fell is wet along its whole shore, however low its swash runs up there.)
    let top = SHORE_DAMP_OVER_FILM * e.z * share + (e.y - SHORE_DAMP_OVER_FILM * e.z) * min(4.0 * share, 1.0);
"""),
("""const SHORE_SOAK: f32 = 0.7;
""","""const SHORE_SOAK: f32 = 0.7;
// The damp sand's height over the swash's film's (water/shore.rs DAMP_OVER_FILM).
const SHORE_DAMP_OVER_FILM: f32 = 2.0;
"""),
])
ed('crates/og-api/api/atmosphere.rs',[
("    /// Seconds for soaked ground to dry once the rain stops.\n","    /// Seconds for soaked ground to dry once the rain stops, and for the banks and shores that water stood on to dry once it has fallen.\n"),
])
