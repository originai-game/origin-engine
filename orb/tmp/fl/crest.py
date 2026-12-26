f='crates/og-env/src/river/mesh.rs'
s=open(f).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("""    /// Which of the cell's probes it holds.
    wet: Wet,
""","""    /// The highest the bed under it stands across the way along x and along
    /// y, in the low half and the high.
    crest: [[f32; 2]; 2],
    /// Which of the cell's probes it holds.
    wet: Wet,
""")
r("        let mut lines = [[false; PROBES]; 2];\n","        let mut lines = [[false; PROBES]; 2];\n        let mut rows = [[[0.0f32; 2]; PROBES]; 2];\n")
r("                bed += height;\n                wet.push(p);\n","""                bed += height;
                wet.push(p);
                for (rows, k) in rows.iter_mut().zip([k % PROBES, k / PROBES]) {
                    rows[k][0] += height;
                    rows[k][1] += 1.0;
                }
""")
r("            wet: held,\n","""            crest: rows.map(|rows| {
                [&rows[..PROBES / 2], &rows[PROBES / 2..]].map(|half| {
                    half.iter()
                        .filter(|[_, n]| *n > 0.0)
                        .fold(f32::MIN, |most, [sum, n]| most.max(sum / n))
                })
            }),
            wet: held,
""")
r("""        // What is open of each cell's sides, low and high along x and y.
        let mut sides = vec![[[0.0f32; 2]; 2]; self.len()];
        for face in &faces {
            let axis = usize::from(face.along_y);
            sides[face.low as usize][axis][1] += face.length;
            sides[face.high as usize][axis][0] += face.length;
        }
""","""        // What is open of each cell's sides, low and high along x and y, and
        // the bed there, weighed by it.
        let mut sides = vec![[[0.0f32; 2]; 2]; self.len()];
        let mut beds = sides.clone();
        for face in &faces {
            let axis = usize::from(face.along_y);
            for (i, side) in [(face.low as usize, 1), (face.high as usize, 0)] {
                sides[i][axis][side] += face.length;
                beds[i][axis][side] += face.length * face.bed.unwrap_or(0.0);
            }
        }
        // A sill inside a cell, higher than the bed at either side, is what
        // the water has to clear at the side it is nearer to.
        for face in &mut faces {
            let axis = usize::from(face.along_y);
            for (i, side) in [(face.low as usize, 1), (face.high as usize, 0)] {
                let (sides, beds) = (sides[i][axis], beds[i][axis]);
                if let Some(part) = &parts[i]
                    && sides[0].min(sides[1]) > 0.0
                    && part.crest[axis][side] > (beds[0] / sides[0]).max(beds[1] / sides[1])
                {
                    face.bed = face.bed.map(|bed| bed.max(part.crest[axis][side]));
                }
            }
        }
""")
open(f,'w').write(s)
