R='crates/og-render/src/'
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)>=1,(path,a[:80])
        s=s.replace(a,b)
    open(path,'w').write(s)
sub(R+'systems/water/river.rs',[('Course::of(&river, false)','Course::of(&river, &[])')])
sub(R+'systems/water/fall/mod.rs',[('''pub(super) fn key(fall: og_env::river::Fall) -> u64 {
    Jet::new(fall).hash
}

''','')])
sub(R+'fields/fluid.rs',[('fn falls(&self, key: u64) -> bool;','fn landed(&self, key: u64) -> bool;')])
sub(R+'systems/fluids/visual_fluid.rs',[('fn falls(&self, key: u64) -> bool {','fn landed(&self, key: u64) -> bool {')])
sub(R+'graph/nodes/prepare_effects.rs',[('f.falls(fall)','f.landed(fall)'),('use super::super::*;\n','use super::super::*;\nuse crate::fluid::FluidWater;\n')])
sub(R+'systems/water/fall/mod.rs',[('once `falls` says','once `landed` says'),('falls: impl Fn(u64) -> bool','landed: impl Fn(u64) -> bool'),('falls(f.1)','landed(f.1)')])
sub(R+'systems/water/prepare.rs',[('falls: impl Fn(u64) -> bool','landed: impl Fn(u64) -> bool'),('view, falls)','view, landed)')])
sub(R+'systems/fluids/fluid3d.rs',[('''        let mut count = self.scratch.len() as u64;
        self.visual.clear();
''','''        let mut count = self.scratch.len() as u64;
        self.visual.clear();
        // The most instances one of the device's buffers holds.
        let limits = device.limits();
        let most = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size)
            / std::mem::size_of::<Instance>() as u64;
        let mut left_out = 0;
'''),('''            self.visual.push(VisualSlot {
''','''            // One too many is not drawn, rather than losing the device.
            if count + u64::from(n + spray) > most {
                left_out += 1;
                continue;
            }
            self.visual.push(VisualSlot {
'''),('''        if count == 0 {
            return None;
        }
        if count > self.capacity {
            self.capacity = count.next_power_of_two();
''','''        if left_out > self.left_out {
            log::warn!(
                "og-render: {left_out} of the frame's simulated fluids are not drawn: their particles pass the {most} this device holds in a buffer; lower og.Fluid3D.maxCount"
            );
        }
        self.left_out = left_out;
        if count == 0 {
            return None;
        }
        if count > self.capacity {
            self.capacity = count.next_power_of_two().min(most.max(count));
'''),('''    pub(crate) visual: Vec<VisualSlot>,
''','''    pub(crate) visual: Vec<VisualSlot>,
    /// How many more the device had no room for.
    left_out: u32,
'''),('''            visual: Vec::new(),
''','''            visual: Vec::new(),
            left_out: 0,
''')])
sub('crates/og-runtime/src/present/atmosphere/water.rs',[('''        ids,
        ..
    } = rs;
    scene.world.water.clear();''','''        ids,
        notes,
        ..
    } = rs;
    #[cfg(feature = "publish")]
    let _ = &notes;
    scene.world.water.clear();'''),
('''    if !rows.is_empty() {
        let ctx = Ctx {''','''    #[cfg(not(feature = "publish"))]
    for (e, _) in crate::present::fx::read_rows::<record::TerrainWater>(
        world,
        layouts.water.terrain_water.as_ref(),
    ) {
        if !rows.iter().any(|row| row.entity == e) {
            notes.push(format!(
                "og.TerrainWater on {} has no og.Water, so its terrain's rivers, lakes and sea are not there: add og.Water to the entity",
                Entity::from_bits(e),
            ));
        }
    }
    if !rows.is_empty() {
        let ctx = Ctx {''')])
