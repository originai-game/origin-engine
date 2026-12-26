def ed(f,rs):
    f='/tmp/wl/'+f; s=open(f).read()
    for a,b in rs:
        assert s.count(a)==1,(f,s.count(a),a[:80]); s=s.replace(a,b)
    open(f,'w').write(s)
ed('crates/og-env/src/river.rs',[
("""    channels: Vec<channel::Channel>,
    beside: Option<Arc<Beside>>,
}
""","""    channels: Vec<channel::Channel>,
    beside: Option<Arc<Beside>>,
    /// Per point, where its water is read. Empty where nothing evolves.
    stands: Arc<[Option<Place>]>,
    /// Per point of those, how high its banks are wet, over the point (m):
    /// where the water stands or stood until they dry.
    soaked: Vec<f32>,
}
"""),
("""#[derive(Clone, Debug)]
pub struct Place {""","""#[derive(Clone, Debug, PartialEq)]
pub struct Place {"""),
("""            channels: Vec::new(),
            beside: None,
        };
""","""            channels: Vec::new(),
            beside: None,
            stands: Arc::default(),
            soaked: Vec::new(),
        };
"""),
("""        river.beside = bed.map(|bed| Arc::new(river.edges(bed)));
        Some(river)
""","""        river.beside = bed.map(|bed| Arc::new(river.edges(bed)));
        if river.evolves() {
            // A lip's water is the reach's it ends, any other point's the one
            // it begins.
            let last = river.points.len() - 1;
            let lips: Vec<usize> = river.falls().iter().map(|f| f.point).collect();
            river.stands = (0..=last)
                .map(|i| {
                    let segment = if i > 0 && (i == last || lips.contains(&i)) {
                        i - 1
                    } else {
                        i
                    };
                    river.place(river.points[i].xz(), segment..segment + 1)
                })
                .collect();
            river.soaked = (0..=last).map(|i| river.stands_at(i)).collect();
        }
        Some(river)
"""),
("""    /// How high this river's end stands where it runs into `other`: as far
""","""    /// How high the water stands over point `i` of the course (m).
    fn stands_at(&self, i: usize) -> f32 {
        let place = self.stands.get(i).and_then(Option::as_ref);
        place.map_or(0.0, |place| {
            self.read(place, |c, i| self.channels[c].reading(i)).level - self.points[i].y
        })
    }

    /// Wet the banks as high as the water stands, and dry what it has left
    /// for `dt` seconds: from the top down, all but a third of it in
    /// `dry_time`.
    pub fn soak(&mut self, dt: f32, dry_time: f32) {
        let keep = og_core::math::exp(-dt / dry_time.max(0.1));
        for i in 0..self.soaked.len() {
            let level = self.stands_at(i);
            self.soaked[i] = level + (self.soaked[i] - level).max(0.0) * keep;
        }
    }

    /// How high the banks at point `i` of the course are still wet over the
    /// water beside them (m): it stood that much higher and has gone down.
    pub fn soaked(&self, i: usize) -> f32 {
        let soaked = self.soaked.get(i);
        soaked.map_or(0.0, |s| (s - self.stands_at(i)).max(0.0))
    }

    /// How high this river's end stands where it runs into `other`: as far
"""),
("""    /// A different grid cannot inherit this discharge.
    pub fn restore_columns(
        &mut self,
        columns: &[[f32; 4]],
        airborne: &[(usize, f32, [f32; 3])],
    ) -> bool {
""","""    /// Per point of the course, how high its banks are wet over it (m).
    pub fn wet_banks(&self) -> &[f32] {
        &self.soaked
    }

    /// A different grid cannot inherit this discharge.
    pub fn restore_columns(
        &mut self,
        columns: &[[f32; 4]],
        airborne: &[(usize, f32, [f32; 3])],
        banks: &[f32],
    ) -> bool {
"""),
("""            != columns.len()
            || airborne""","""            != columns.len()
            || self.soaked.len() != banks.len()
            || airborne"""),
("""            cell.momentum = Vec2::new(x, z);
        }
        true
""","""            cell.momentum = Vec2::new(x, z);
        }
        self.soaked.copy_from_slice(banks);
        true
"""),
])
ed('crates/og-runtime/src/bind/water/currents.rs',[
("""//! Hydraulic state lives in the simulation snapshot. Cells and water in flight
//! travel""","""//! Hydraulic state lives in the simulation snapshot. Cells, water in flight and
//! how high the banks are wet travel"""),
("    Saved(Vec3, u64, Vec<[f32; 4]>, Vec<Parcel>),","    Saved(Vec3, u64, Vec<[f32; 4]>, Vec<Parcel>, Vec<f32>),"),
("                Flow::Saved(origin, key, cells, airborne)\n","                Flow::Saved(origin, key, cells, airborne, banks)\n"),
("r.restore_columns(cells, airborne)","r.restore_columns(cells, airborne, banks)"),
("""                    write_parcels(&mut w, r.airborne());
""","""                    write_parcels(&mut w, r.airborne());
                    write_banks(&mut w, r.wet_banks());
"""),
("Flow::Saved(origin, key, cells, parcels) => {","Flow::Saved(origin, key, cells, parcels, banks) => {"),
("""                    write_parcels(&mut w, parcels.iter().copied());
""","""                    write_parcels(&mut w, parcels.iter().copied());
                    write_banks(&mut w, banks);
"""),
("""impl StateBlock for Currents {""","""fn write_banks(w: &mut ByteWriter<'_>, banks: &[f32]) {
    w.length(banks.len());
    for &height in banks {
        w.f32(height);
    }
}

impl StateBlock for Currents {"""),
("""            rivers.push(Flow::Saved(origin, key, cells, airborne));
""","""            let mut banks = Vec::new();
            for _ in 0..r.count(4)? {
                let height = r.f32()?;
                if !height.is_finite() {
                    return Err(r.error("invalid wet bank"));
                }
                banks.push(height);
            }
            rivers.push(Flow::Saved(origin, key, cells, airborne, banks));
"""),
])
s=open('/tmp/wl/crates/og-runtime/src/bind/water/currents.rs').read()
s=s.replace("water.advance(&mut bodies, 1. / 60.);","water.advance(&mut bodies, 1. / 60., 60.);")
open('/tmp/wl/crates/og-runtime/src/bind/water/currents.rs','w').write(s)
ed('crates/og-runtime/src/bind/water.rs',[
("""    pub(crate) fn advance(&self, bodies: &mut [og_physics::WaterBody], dt: f32) {
""","""    /// Runs the rivers on by `dt`, their banks drying in `dry_time` seconds.
    pub(crate) fn advance(
        &self,
        bodies: &mut [og_physics::WaterBody],
        dt: f32,
        dry_time: f32,
    ) {
"""),
("                river.advance(dt);\n","                river.advance(dt);\n                river.soak(dt, dry_time);\n"),
])
ed('crates/og-runtime/src/bind/physics_ext/environment.rs',[
("""    crate::bind::wind::STATE,
    "og.WindMotor",
""","""    crate::bind::wind::STATE,
    crate::bind::weather::STATE,
    "og.WindMotor",
"""),
("""                eng.modules.water.advance(&mut bodies, ctx.scaled_dt());
""","""                let weather = eng.state.borrow().layouts.get(crate::bind::weather::STATE).cloned();
                let ground = r.declared_resource::<record::WeatherState>(weather.as_ref())?;
                let dry_time = ground.unwrap_or_default().dry_time;
                let dt = ctx.scaled_dt();
                eng.modules.water.advance(&mut bodies, dt, dry_time);
"""),
])
ed('crates/og-render/src/systems/water/shore.rs',[
("""            let alike = (LAP""","""            let alike = (course.soaked(b + 1) - course.soaked(a)).abs() <= 0.25 * film
                && (LAP"""),
("""                    [depths[a + 1], 0.0, 0.0, 0.0],
""","""                    [depths[a + 1], 0.0, course.soaked(a + 1), 0.0],
"""),
("""            [over(depths), f32::from(lips.contains(&b)), 0.0, 0.0],
""","""            [
                over(depths),
                f32::from(lips.contains(&b)),
                (a..=b).map(|i| course.soaked(i)).fold(0.0, f32::max),
                0.0,
            ],
"""),
("""/// whether it ends at a fall's lip (1), nothing, and how far from the eye the nearest reach left
/// out is (0: none is), before which the wet fades out. Zero rows past
/// them.
""","""/// whether it ends at a fall's lip (1), how high over it the banks are still
/// wet from when it stood higher, and how far from the eye the nearest reach
/// left out is (0: none is), before which the wet fades out. Zero rows past
/// them.
"""),
])
ed('crates/og-render-data/shaders/weather_surface.wgsl',[
("""  let damp = SHORE_BANK_DAMP + 2.0 * head;
""","""  // Where the water stood higher the bank dries from the top down, its film long gone.
  let damp = SHORE_BANK_DAMP + 2.0 * head + wet.z;
"""),
])
