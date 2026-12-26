s=open('/tmp/river.final.rs').read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
r("use og_env::river::{Place, River};","use og_env::river::{Part, Place, River};")
r("""    spots: Vec<Option<Spot>>,
    reaches: Vec<Reach>,
}
""","""    spots: Vec<Option<Spot>>,
    reaches: Vec<Reach>,
    /// What each row reads of the water, in order, and the last number that
    /// was stamped with when it was read.
    read: Vec<(Vec<Part>, u64)>,
}
""")
r("""        indices,
        spots,
        reaches,
    }
}
""","""        indices,
        spots,
        reaches,
        read: vec![Default::default(); n],
    }
}
""")
r("""struct Ribbon {
    vertices: Vec<Vertex>,
    flow: Vec<[u16; 4]>,
}
""","""struct Ribbon {
    vertices: Vec<Vertex>,
    flow: Vec<[u16; 4]>,
}

/// The runs of rows that `changed`.
fn runs(changed: &[bool]) -> impl Iterator<Item = Range<usize>> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let from = at + changed[at..].iter().position(|c| *c)?;
        at = from + changed[from..].iter().take_while(|c| **c).count();
        Some(from..at)
    })
}
""")
r("""/// `sweep` with the water of `river` in it: at the water's height, and what
/// the surface reads of its flow.
fn ribbon(river: &River, sweep: &mut Sweep) -> Ribbon {
""","""/// `sweep` with the water of `river` in it: at the water's height, and what
/// the surface reads of its flow.
fn ribbon(river: &River, sweep: &mut Sweep) -> Ribbon {
    let rows = sweep.course.points.len().max(1);
    let mut ribbon = Ribbon {
        vertices: sweep.vertices.clone(),
        flow: vec![[0; 4]; ACROSS as usize * rows],
    };
    fill(river, sweep, &mut ribbon);
    ribbon
}

/// Read into the rows of `ribbon` the water of `river` that changed since
/// they were read. Which did.
fn fill(river: &River, sweep: &mut Sweep, ribbon: &mut Ribbon) -> Vec<bool> {
""")
r("""        spots,
        reaches,
        ..
    } = sweep;
    let course = &*course;
    let mut vertices = vertices.clone();
    let mut flow = vec![[0; 4]; ACROSS as usize * course.points.len().max(1)];
""","""        spots,
        reaches,
        read,
        ..
    } = sweep;
    let (course, laid) = (&*course, &*vertices);
    let Ribbon { vertices, flow } = ribbon;
    let mut changed = vec![false; read.len()];
""")
r("""            let mut sampled = [false; SECTION];
            let mut ground""","""            let (parts, stamp) = &mut read[i];
            let latest = |parts: &[Part]| parts.iter().map(|p| river.stamp(*p)).max();
            if !parts.is_empty() && latest(parts) == Some(*stamp) {
                continue;
            }
            changed[i] = true;
            let first = reach.base + (i - from) * SECTION;
            row.copy_from_slice(&laid[first..first + SECTION]);
            let mut moved = parts.is_empty();
            let mut sampled = [false; SECTION];
            let mut ground""")
r("""                        spot.beside = Some((steps as u32, [find(-1.0), find(1.0)]));
""","""                        spot.beside = Some((steps as u32, [find(-1.0), find(1.0)]));
                        moved = true;
""")
r("""            extend_banks(row, &sampled, &depths, &ground, lip);
""","""            extend_banks(row, &sampled, &depths, &ground, lip);
            if moved {
                let beside = |spot: &Spot| {
                    let beside = spot.beside.iter().flat_map(|(_, at)| at.iter().flatten());
                    std::iter::once(&spot.at)
                        .chain(beside)
                        .flat_map(|place| river.parts(place))
                        .collect::<Vec<_>>()
                };
                *parts = spots.iter().flatten().flat_map(beside).collect();
                parts.sort_unstable();
                parts.dedup();
            }
            *stamp = latest(parts).unwrap_or(0);
""")
r("        if course.station[from].1 == 1.0 {\n            let (behind","        if course.station[from].1 == 1.0 && (changed[from] || changed[from + 1]) {\n            changed[from] = true;\n            let (behind")
r("""    Ribbon { vertices, flow }
}

// The sweep""","""    changed
}

// The sweep""")
r("""    course: Arc<River>,
    sweep: Sweep,""","""    course: Arc<River>,
    sweep: Sweep,""",s.count("    course: Arc<River>,\n    sweep: Sweep,"))
r("""    pub course: Arc<River>,
    sweep: Sweep,
""","""    pub course: Arc<River>,
    sweep: Sweep,
    ribbon: Ribbon,
""")
r("        let Ribbon { vertices, flow } = ribbon(&course, &mut sweep);","        let ribbon = ribbon(&course, &mut sweep);\n        let Ribbon { vertices, flow } = &ribbon;")
r("bytemuck::cast_slice(&flow),","bytemuck::cast_slice(flow),")
r("""                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX""","""                bytemuck::cast_slice(vertices),
                wgpu::BufferUsages::VERTEX""")
r("            sweep,\n            course,\n            fluid,","            sweep,\n            ribbon,\n            course,\n            fluid,")
a=s.index("        let data = ribbon(course, &mut self.sweep);"); b=s.index("        self.course = course.clone();",a)
s=s[:a]+"""        let changed = fill(course, &mut self.sweep, &mut self.ribbon);
        let texture = self.flow.texture();
        let across = ACROSS as usize;
        for rows in runs(&changed) {
            let vertices = rows.start * SECTION..rows.end * SECTION;
            crate::traffic::write_buffer(
                queue,
                &self.vertices,
                (vertices.start * size_of::<Vertex>()) as u64,
                bytemuck::cast_slice(&self.ribbon.vertices[vertices]),
            );
            crate::traffic::write_texture(
                queue,
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: rows.start as u32,
                        z: 0,
                    },
                    ..texture.as_image_copy()
                },
                bytemuck::cast_slice(
                    &self.ribbon.flow[rows.start * across..rows.end * across],
                ),
                wgpu::TexelCopyBufferLayout {
                    bytes_per_row: Some(ACROSS * 8),
                    ..Default::default()
                },
                wgpu::Extent3d {
                    height: rows.len() as u32,
                    ..texture.size()
                },
            );
        }
"""+s[b:]
open('/tmp/next/render_river.rs','w').write(s)
