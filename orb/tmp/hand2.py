R='/home/user/workspace/repo/crates/og-render/src/systems/water/'
def ed(p,*subs):
    s=open(R+p).read()
    for a,b in subs:
        assert s.count(a)==1,(p,a[:90],s.count(a)); s=s.replace(a,b)
    open(R+p,'w').write(s)
# ---- curtain
p='fall/curtain.rs'; s=open(R+p).read()
s=s.replace('''/// The rows over the brink and down the flight; with `brink_only`, over
/// the brink to the lip.
fn rows(jet: &Jet, brink_only: bool) -> Vec<Row> {''','''/// The rows over the brink and down the flight.
fn rows(jet: &Jet) -> Vec<Row> {''')
s=s.replace('''    let last = if brink_only { 0 } else { n };
''','').replace("for r in 0..=last {","for r in 0..=n {")
i=s.index("/// The curtains of a river's falls (`jets`"); 
new='''/// One fall's rows in the curtains' indices.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sheet {
    /// Its [`og_env::river::Fall::point`].
    pub point: usize,
    /// Its first index, and how many lie between two of its rows.
    first: u32,
    strip: u32,
    /// The seconds since each row's water left the lip.
    seconds: Vec<f32>,
}

impl Sheet {
    /// The indices of the water that left the lip between `mesh` seconds
    /// ago, over the brink too if that reaches the lip or it is told to.
    pub fn of(&self, mesh: [f32; 2], brink: bool) -> [Range<u32>; 2] {
        let strips = |from: usize, to: usize| {
            self.first + from as u32 * self.strip..self.first + to.max(from) as u32 * self.strip
        };
        let brink = if brink || mesh[0] <= 0.0 {
            BRINK_ROWS
        } else {
            0
        };
        // The strips that hold any of it: its ends lie within one.
        let falling = &self.seconds[BRINK_ROWS..];
        let from = falling.partition_point(|&s| s <= mesh[0]).max(1) - 1;
        let to = falling
            .partition_point(|&s| s < mesh[1])
            .min(falling.len() - 1);
        [
            strips(0, brink),
            strips(BRINK_ROWS + from, BRINK_ROWS + to),
        ]
    }
}

/// The curtains of a river's falls (`jets`, in the body's frame): their
/// vertices, their triangles' indices, each wound anticlockwise seen from
/// outside the curtain, and where each fall's lie.
pub(super) fn curtains(jets: &[Jet]) -> (Vec<CurtainVertex>, Vec<u32>, Vec<Sheet>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut sheets = Vec::with_capacity(jets.len());
    for jet in jets {
        let rows = rows(jet);
'''
j=s.index("        let widest = rows.iter()",i)
s=s[:i]+new+s[j:]
s=s.replace('''        for r in 0..rows.len() as u32 - 1 {
''','''        sheets.push(Sheet {
            point: jet.fall.point,
            first: indices.len() as u32,
            strip: 6 * stride,
            seconds: rows.iter().map(|r| r.seconds).collect(),
        });
        for r in 0..rows.len() as u32 - 1 {
''')
s=s.replace("    (vertices, indices)\n}","    (vertices, indices, sheets)\n}")
s=s.replace("use glam::{Vec3, Vec3Swizzles};\n","use glam::{Vec3, Vec3Swizzles};\nuse std::ops::Range;\n",1)
open(R+p,'w').write(s)
# ---- mod
ed('fall/mod.rs',
('''//!   few falls that look largest are fluids ([`fluid`], the host drawing
//!   them with the scene's) where the device simulates them: such a one's
//!   curtain is only its brink, and not that where the river solves it
//!   ([`River::resolves`]). One that was a curtain stays it until the
//!   fluid has fallen its height, so the water never stops between them;
''','''//!   falls that look largest are fluids ([`fluid`], the host drawing them
//!   with the scene's) where the device simulates them: such a one's
//!   curtain is only its brink, and not that where the river solves it
//!   ([`River::resolves`]). Water falls as what it left the lip as: a
//!   curtain that becomes a fluid falls away ahead of it, and one that
//!   takes a fluid's place comes down behind it;
'''),
('''#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FallDraw {
    /// The body's index in the frame's bodies.
    pub body: usize,
    /// Its course in [`Falls`]'s keeping.
    slot: usize,
}
''','''#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FallDraw {
    /// The body's index in the frame's bodies.
    pub body: usize,
    /// Its course in [`Falls`]'s keeping.
    slot: usize,
    /// The indices of its curtains to draw.
    curtains: Vec<Range<u32>>,
}
'''),
('''    /// Each river body's index, and its falls the meshes leave to its fluids.
    left: Vec<(usize, Vec<usize>)>,
''','''    /// Each river body's index, and the lips no curtain hangs from.
    bare: Vec<(usize, Vec<usize>)>,
'''),
('''    /// The falls ([`og_env::river::Fall::point`]) of the frame's body `body`
    /// whose water in the air no mesh draws: a fluid's, or none at all.
    pub fn left(&self, body: usize) -> &[usize] {
        let of = self.left.iter().find(|(b, _)| *b == body);
''','''    /// The falls ([`og_env::river::Fall::point`]) of the frame's body `body`
    /// whose lips no curtain hangs from: a fluid's, or dry.
    pub fn bare(&self, body: usize) -> &[usize] {
        let of = self.bare.iter().find(|(b, _)| *b == body);
'''),
('''    /// and the falls it left out ([`FallsFrame::left`]).
    mist: f32,
    spray: f32,
    left: Vec<usize>,
    /// Its curtains' vertices, indices and index count.
    curtain: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
''','''    /// and the falls whose pools it leaves alone: the fluids'.
    mist: f32,
    spray: f32,
    left: Vec<usize>,
    /// Every fall's curtain: their vertices and indices, and where each lies.
    curtain: Option<(wgpu::Buffer, wgpu::Buffer, Arc<[curtain::Sheet]>)>,
'''),
('''        left: &[usize],
    ) -> Course {
        let mut jets: Vec<Jet> = course.falls().into_iter().map(Jet::new).collect();
        let leaves = |j: &Jet| left.contains(&j.fall.point);
        // The river's own surface runs to a lip it is solved to.
        let drawn: Vec<(Jet, bool)> = jets
            .iter()
            .map(|j| (*j, leaves(j)))
            .filter(|(j, left)| !(*left && course.resolves(j.fall.point)))
            .collect();
        let (vertices, indices) = curtain::curtains(&drawn);
        // Simulated falls generate spray, mist and pressure from contacts.
        // Only the mesh fallback needs predicted emitters and impacts.
        jets.retain(|j| !leaves(j));
''','''        left: &[usize],
        before: Option<&Course>,
    ) -> Course {
        let mut jets: Vec<Jet> = course.falls().into_iter().map(Jet::new).collect();
'''),
('''        let curtain = (!indices.is_empty()).then(|| {
            (
''','''        let curtain = before.and_then(|c| c.curtain.clone()).or_else(|| {
            let (vertices, indices, sheets) = curtain::curtains(&jets);
            (!indices.is_empty()).then(|| (
'''),
('''                    wgpu::BufferUsages::INDEX,
                ),
                indices.len() as u32,
            )
        });
''','''                    wgpu::BufferUsages::INDEX,
                ),
                sheets.into(),
            ))
        });
        // Simulated falls generate spray, mist and pressure from contacts.
        // Only the curtains need predicted emitters and impacts.
        jets.retain(|j| !left.contains(&j.fall.point));
'''),
('''    /// (the frame's coordinates). A fall the host drew as a fluid
    /// ([`FallFluids`]) is left to `fluids`, where the device simulates
    /// them; one a curtain was drawn of, once its fluid has landed. Courses
    /// no body draws any more are let go.
''','''    /// (the frame's coordinates). What the host drew as a fluid
    /// ([`FallFluids`]) is left to it where the device simulates them
    /// (`fluids`). Courses no body draws any more are let go.
'''),
('''        fluids: Option<&impl FluidWater>,
    ) -> FallsFrame {
''','''        fluids: bool,
    ) -> FallsFrame {
'''),
)
p='fall/mod.rs'; s=open(R+p).read()
i=s.index("            let mut same = self.courses.iter();"); j=s.index("            let found = self\n",i)
s=s[:i]+'''            // Of each fall the water its curtain draws, by how many seconds
            // ago it left the lip.
            let falls: Vec<(Jet, [f32; 2])> = (river.course.falls().into_iter())
                .map(|fall| {
                    let fluid = river.fluids.iter().find(|f| f.point == fall.point);
                    let mesh = match fluid.filter(|_| fluids) {
                        _ if dry(&river.course, fall.point) => [f32::INFINITY; 2],
                        Some(fluid) => fluid.mesh,
                        None => [0.0, f32::INFINITY],
                    };
                    (Jet::new(fall), mesh)
                })
                .collect();
            let points = |of: &dyn Fn(&Jet, [f32; 2]) -> bool| -> Vec<usize> {
                let falls = falls.iter().filter(|(jet, mesh)| of(jet, *mesh));
                falls.map(|(jet, _)| jet.fall.point).collect()
            };
            let left = points(&|jet, [from, to]| from > jet.time || to < jet.time);
            let bare = points(&|_, [from, _]| from > 0.0);
'''+s[j:]
s=s.replace('''                self.courses.push(Course::new(
                    device,
                    queue,
                    &river.course,
                    mist,
                    spray,
                    &left,
                ));
''','''                let mut same = self.courses.iter();
                let before = same.find(|c| c.course.same_course(&river.course));
                let made = Course::new(device, queue, &river.course, mist, spray, &left, before);
                self.courses.push(made);
''')
s=s.replace('''            slots.push((i, slot));
            every.push((i, left));
''','''            let mut curtains: Vec<Range<u32>> = Vec::new();
            if let Some((_, _, sheets)) = &self.courses[slot].curtain {
                for (sheet, (_, mesh)) in sheets.iter().zip(&falls) {
                    // The river's own surface runs to a lip it is solved to.
                    let brink = mesh[0].is_finite() && !river.course.resolves(sheet.point);
                    for part in sheet.of(*mesh, brink).into_iter().filter(|p| !p.is_empty()) {
                        match curtains.last_mut() {
                            Some(last) if last.end == part.start => last.end = part.end,
                            _ => curtains.push(part),
                        }
                    }
                }
            }
            slots.push((i, slot, curtains));
            every.push((i, bare));
''')
s=s.replace("            left: every,\n            ..FallsFrame","            bare: every,\n            ..FallsFrame")
s=s.replace("        for (body, slot) in slots {","        for (body, slot, curtains) in slots {")
s=s.replace('''            if c.curtain.is_some() || c.blob_buffer.is_some() {
                frame.draws.push(FallDraw { body, slot });
            }''','''            if !curtains.is_empty() || c.blob_buffer.is_some() {
                frame.draws.push(FallDraw {
                    body,
                    slot,
                    curtains,
                });
            }''')
s=s.replace('''            if let Some((vertices, indices, count)) = &c.curtain {
''','''            if let Some((vertices, indices, _)) = &c.curtain
                && !d.curtains.is_empty()
            {
''')
s=s.replace('''                pass.draw_indexed(0..*count, 0, 0..1);
                calls += 1;
''','''                for part in &d.curtains {
                    pass.draw_indexed(part.clone(), 0, 0..1);
                    calls += 1;
                }
''')
s=s.replace("use crate::fluid::FluidWater;\n","").replace("use og_env::river::River;\nuse std::sync::Arc;","use og_env::river::River;\nuse std::ops::Range;\nuse std::sync::Arc;")
open(R+p,'w').write(s)
ed('fields.rs',("self.falls_frame.left(i)","self.falls_frame.bare(i)"),("let left = self","let bare = self"),("left.filter(|&p|","bare.filter(|&p|"))
ed('disturbance.rs',("r.fluids.iter().map(|f| f.1)","r.fluids.iter().map(|f| f.key)"))
